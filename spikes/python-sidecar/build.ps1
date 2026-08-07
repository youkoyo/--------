# Route A spike: package the OCR sidecar with PyInstaller.
# Usage: powershell -File spikes/python-sidecar/build.ps1
$ErrorActionPreference = "Stop"
$here = Split-Path -Parent $MyInvocation.MyCommand.Path
python -m PyInstaller --onefile --name ocr-sidecar-spike `
    --distpath "$here/dist" --workpath "$here/build" `
    "$here/ocr_spike.py"
Write-Host "Built: $here/dist/ocr-sidecar-spike.exe"
Get-Item "$here/dist/ocr-sidecar-spike.exe" | Select-Object Name, Length
