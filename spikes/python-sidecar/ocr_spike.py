"""Task 0 spike — Route A: minimal Python OCR sidecar.

JSON Lines protocol, one process, stdin/stdout:
  request : {"type": "ocr", "request_id": str, "page_path": str, "languages": [str]}
  response: {"type": "ocr_result"|"error", "request_id": str, ...}

The OCR adapter is pluggable:
  - "stub"     : returns fixed boxes; validates protocol + packaging with zero models
  - "rapidocr" : uses rapidocr_onnxruntime (needs: pip install rapidocr_onnxruntime)
  - "mangaocr" : uses manga-ocr for Japanese (needs: pip install manga-ocr torch)

Run:  python ocr_spike.py            # protocol loop on stdin/stdout
      python ocr_spike.py --selftest # stub round-trip check, no stdin needed
"""

import json
import sys
import time

# The protocol is UTF-8 JSON Lines regardless of the host console code page
# (Windows defaults to GBK/CP1252, which mangles non-ASCII OCR text).
sys.stdin.reconfigure(encoding="utf-8")
sys.stdout.reconfigure(encoding="utf-8")

ADAPTER = "stub"  # switched by --adapter flag


def stub_analyze(page_path: str, languages: list[str]) -> dict:
    time.sleep(0.05)
    return {
        "boxes": [
            {
                "id": "stub-1",
                "text": "スタブ結果",
                "polygon": [[1050, 120], [1480, 120], [1480, 760], [1050, 760]],
                "confidence": 0.99,
                "language": languages[0] if languages else "ja",
                "vertical": True,
                "bubble_id": "b1",
            }
        ],
        "reading_order": ["stub-1"],
        "bubble_regions": [[[1050, 120], [1480, 120], [1480, 760], [1050, 760]]],
    }


def rapidocr_analyze(page_path: str, languages: list[str]) -> dict:
    from rapidocr_onnxruntime import RapidOCR  # deferred: optional dependency

    engine = rapidocr_analyze._engine
    result, _ = engine(page_path)
    boxes = []
    for i, item in enumerate(result or []):
        points, text, conf = item
        boxes.append({
            "id": f"r-{i}",
            "text": text,
            "polygon": [[float(x), float(y)] for x, y in points],
            "confidence": float(conf),
            "language": languages[0] if languages else "unknown",
            "vertical": False,
            "bubble_id": None,
        })
    return {
        "boxes": boxes,
        "reading_order": [b["id"] for b in boxes],
        "bubble_regions": [],
    }


def get_adapter(name: str):
    if name == "stub":
        return stub_analyze
    if name == "rapidocr":
        from rapidocr_onnxruntime import RapidOCR

        rapidocr_analyze._engine = RapidOCR()
        return rapidocr_analyze
    raise ValueError(f"unknown adapter: {name}")


def handle(req: dict, analyze) -> dict:
    rid = req.get("request_id")
    try:
        if req.get("type") != "ocr":
            raise ValueError(f"unknown request type: {req.get('type')}")
        started = time.perf_counter()
        analysis = analyze(req["page_path"], req.get("languages", []))
        elapsed_ms = round((time.perf_counter() - started) * 1000, 1)
        return {"type": "ocr_result", "request_id": rid, "elapsed_ms": elapsed_ms, **analysis}
    except Exception as exc:  # protocol guarantee: exactly one response per request
        return {"type": "error", "request_id": rid, "error": str(exc)}


def main() -> None:
    global ADAPTER
    args = sys.argv[1:]
    if "--adapter" in args:
        ADAPTER = args[args.index("--adapter") + 1]
    analyze = get_adapter(ADAPTER)

    if "--selftest" in args:
        page = str((__file__ and __import__("pathlib").Path(__file__).parent.parent / "fixtures" / "pages" / "ja-vertical.png"))
        req = {"type": "ocr", "request_id": "t-1", "page_path": page, "languages": ["ja"]}
        resp = handle(req, analyze)
        assert resp["request_id"] == "t-1", "request_id must round-trip"
        print(json.dumps(resp, ensure_ascii=False, indent=2))
        return

    for line in sys.stdin:
        line = line.strip()
        if not line:
            continue
        resp = handle(json.loads(line), analyze)
        sys.stdout.write(json.dumps(resp, ensure_ascii=False) + "\n")
        sys.stdout.flush()


if __name__ == "__main__":
    main()
