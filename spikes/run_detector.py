"""Task 0 spike: run the RT-DETR comic text/bubble detector on a page.

Reference implementation for Route A and ground truth for checking Route B's
Rust output. Prints one JSON report with detections and timings.

Usage:
    .venv/Scripts/python.exe spikes/run_detector.py spikes/fixtures/pages/ja-vertical.png
"""

import json
import sys
import time

import cv2
import numpy as np
import onnxruntime as ort

MODEL = "spikes/models/detector.onnx"
INPUT = 640
CONF_THRESHOLD = 0.35
# HF RTDetrImageProcessor defaults
MEAN = np.array([0.485, 0.456, 0.406], dtype=np.float32)
STD = np.array([0.229, 0.224, 0.225], dtype=np.float32)
# From the model card (hf.co/ogkalu/comic-text-and-bubble-detector)
CLASSES = {0: "bubble", 1: "text_bubble", 2: "text_free"}


def main(page: str) -> None:
    t0 = time.perf_counter()
    session = ort.InferenceSession(MODEL, providers=["CPUExecutionProvider"])
    load_ms = (time.perf_counter() - t0) * 1000

    img = cv2.imread(page)
    orig_h, orig_w = img.shape[:2]
    rgb = cv2.cvtColor(cv2.resize(img, (INPUT, INPUT)), cv2.COLOR_BGR2RGB)
    tensor = (rgb.astype(np.float32) / 255.0 - MEAN) / STD
    tensor = tensor.transpose(2, 0, 1)[np.newaxis, ...]
    sizes = np.array([[orig_w, orig_h]], dtype=np.int64)

    t1 = time.perf_counter()
    labels, boxes, scores = session.run(
        ["labels", "boxes", "scores"],
        {"images": tensor, "orig_target_sizes": sizes},
    )
    infer_ms = (time.perf_counter() - t1) * 1000

    detections = []
    for label, box, score in zip(labels[0], boxes[0], scores[0]):
        if score < CONF_THRESHOLD:
            continue
        x0, y0, x1, y1 = (float(v) for v in box)
        detections.append(
            {
                "id": f"d-{len(detections)}",
                "kind": CLASSES.get(int(label), f"class-{label}"),
                "confidence": round(float(score), 4),
                "rect": [
                    max(0.0, min(x0, orig_w)),
                    max(0.0, min(y0, orig_h)),
                    max(0.0, min(x1, orig_w)),
                    max(0.0, min(y1, orig_h)),
                ],
            }
        )

    print(
        json.dumps(
            {
                "page": page,
                "model": MODEL,
                "load_ms": round(load_ms, 1),
                "infer_ms": round(infer_ms, 1),
                "detections": detections,
            },
            indent=2,
            ensure_ascii=False,
        )
    )


if __name__ == "__main__":
    main(sys.argv[1])
