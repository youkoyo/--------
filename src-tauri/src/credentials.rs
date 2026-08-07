use std::path::PathBuf;

use keyring::Entry;

use crate::import::AppError;

const SERVICE: &str = "com.localmanga.reader";
const ACCOUNT: &str = "translation-api-key";

/// 把密钥保存位置与上层服务解耦，生产环境使用 Windows Credential Manager。
pub trait CredentialStore: Send + Sync {
    fn api_key(&self) -> Result<Option<String>, AppError>;
    fn save_api_key(&self, value: &str) -> Result<(), AppError>;
    fn clear_api_key(&self) -> Result<(), AppError>;
}

pub struct WindowsCredentialStore;

fn credential_error(_: keyring::Error) -> AppError {
    AppError("无法访问系统凭据库，请检查 Windows 凭据管理器".into())
}

fn entry() -> Result<Entry, AppError> {
    Entry::new(SERVICE, ACCOUNT).map_err(credential_error)
}

impl CredentialStore for WindowsCredentialStore {
    fn api_key(&self) -> Result<Option<String>, AppError> {
        match entry()?.get_password() {
            Ok(value) => Ok(Some(value)),
            Err(keyring::Error::NoEntry) => Ok(None),
            Err(error) => Err(credential_error(error)),
        }
    }

    fn save_api_key(&self, value: &str) -> Result<(), AppError> {
        entry()?.set_password(value).map_err(credential_error)
    }

    fn clear_api_key(&self) -> Result<(), AppError> {
        match entry()?.delete_credential() {
            Ok(()) | Err(keyring::Error::NoEntry) => Ok(()),
            Err(error) => Err(credential_error(error)),
        }
    }
}

/// DPAPI 加密文件存储。部分机器的 Windows 凭据管理器写入不落盘
/// （CredWriteW 报告成功但凭据从未持久化），此时回退到此存储。
/// 加密密钥由 Windows 按当前登录用户派生，安全语义与凭据管理器一致。
pub struct DpapiFileCredentialStore {
    path: PathBuf,
}

impl DpapiFileCredentialStore {
    pub fn new(path: PathBuf) -> Self {
        Self { path }
    }
}

impl CredentialStore for DpapiFileCredentialStore {
    fn api_key(&self) -> Result<Option<String>, AppError> {
        let encoded = match std::fs::read_to_string(&self.path) {
            Ok(content) => content,
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(None),
            Err(error) => return Err(AppError(format!("读取凭据文件失败：{error}"))),
        };
        let blob = decode_hex(encoded.trim()).ok_or_else(|| AppError("凭据文件格式损坏".into()))?;
        let plain = dpapi_unprotect(&blob)?;
        String::from_utf8(plain)
            .map(Some)
            .map_err(|_| AppError("凭据文件编码损坏".into()))
    }

    fn save_api_key(&self, value: &str) -> Result<(), AppError> {
        let blob = dpapi_protect(value.as_bytes())?;
        if let Some(parent) = self.path.parent() {
            std::fs::create_dir_all(parent)
                .map_err(|error| AppError(format!("创建凭据目录失败：{error}")))?;
        }
        std::fs::write(&self.path, encode_hex(&blob))
            .map_err(|error| AppError(format!("写入凭据文件失败：{error}")))
    }

    fn clear_api_key(&self) -> Result<(), AppError> {
        match std::fs::remove_file(&self.path) {
            Ok(()) => Ok(()),
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(()),
            Err(error) => Err(AppError(format!("删除凭据文件失败：{error}"))),
        }
    }
}

/// 首选系统凭据库；保存后立即读回验证，写入未生效时自动降级到备用存储。
pub struct ResilientCredentialStore {
    primary: Box<dyn CredentialStore>,
    fallback: Box<dyn CredentialStore>,
}

impl ResilientCredentialStore {
    pub fn new(primary: Box<dyn CredentialStore>, fallback: Box<dyn CredentialStore>) -> Self {
        Self { primary, fallback }
    }
}

impl CredentialStore for ResilientCredentialStore {
    fn api_key(&self) -> Result<Option<String>, AppError> {
        match self.primary.api_key() {
            Ok(Some(value)) => Ok(Some(value)),
            Ok(None) | Err(_) => self.fallback.api_key(),
        }
    }

    fn save_api_key(&self, value: &str) -> Result<(), AppError> {
        let primary_persisted = self.primary.save_api_key(value).is_ok()
            && self.primary.api_key().ok().flatten().as_deref() == Some(value);
        if primary_persisted {
            // 主存储健康：清掉备用存储里的旧值，避免主存储清空后旧密钥复活
            let _ = self.fallback.clear_api_key();
            return Ok(());
        }
        self.fallback.save_api_key(value)
    }

    fn clear_api_key(&self) -> Result<(), AppError> {
        let primary = self.primary.clear_api_key();
        let fallback = self.fallback.clear_api_key();
        primary.and(fallback)
    }
}

fn dpapi_protect(data: &[u8]) -> Result<Vec<u8>, AppError> {
    use windows::core::PCWSTR;
    use windows::Win32::Foundation::{LocalFree, HLOCAL};
    use windows::Win32::Security::Cryptography::{CryptProtectData, CRYPT_INTEGER_BLOB};

    let input = CRYPT_INTEGER_BLOB {
        cbData: data.len() as u32,
        pbData: data.as_ptr() as *mut u8,
    };
    let mut output = CRYPT_INTEGER_BLOB::default();
    unsafe {
        CryptProtectData(&input, PCWSTR::null(), None, None, None, 0, &mut output)
            .map_err(|error| AppError(format!("系统数据加密失败：{error}")))?;
        let bytes = std::slice::from_raw_parts(output.pbData, output.cbData as usize).to_vec();
        let _ = LocalFree(Some(HLOCAL(output.pbData as *mut _)));
        Ok(bytes)
    }
}

fn dpapi_unprotect(blob: &[u8]) -> Result<Vec<u8>, AppError> {
    use windows::Win32::Foundation::{LocalFree, HLOCAL};
    use windows::Win32::Security::Cryptography::{CryptUnprotectData, CRYPT_INTEGER_BLOB};

    let input = CRYPT_INTEGER_BLOB {
        cbData: blob.len() as u32,
        pbData: blob.as_ptr() as *mut u8,
    };
    let mut output = CRYPT_INTEGER_BLOB::default();
    unsafe {
        CryptUnprotectData(&input, None, None, None, None, 0, &mut output)
            .map_err(|error| AppError(format!("系统数据解密失败：{error}")))?;
        let bytes = std::slice::from_raw_parts(output.pbData, output.cbData as usize).to_vec();
        let _ = LocalFree(Some(HLOCAL(output.pbData as *mut _)));
        Ok(bytes)
    }
}

fn encode_hex(bytes: &[u8]) -> String {
    let mut out = String::with_capacity(bytes.len() * 2);
    for byte in bytes {
        out.push_str(&format!("{byte:02x}"));
    }
    out
}

fn decode_hex(text: &str) -> Option<Vec<u8>> {
    if text.len() % 2 != 0 {
        return None;
    }
    (0..text.len() / 2)
        .map(|i| u8::from_str_radix(&text[i * 2..i * 2 + 2], 16).ok())
        .collect()
}
