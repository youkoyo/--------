"""Task 0 spike helper: dump an ONNX model's input/output tensors.

Usage:
    .venv/Scripts/python.exe spikes/inspect_model.py spikes/models/detector.onnx
"""

import sys

import onnx


def dims_of(value_info):
    return [
        d.dim_param or d.dim_value
        for d in value_info.type.tensor_type.shape.dim
    ]


def main(path: str) -> None:
    model = onnx.load(path)
    print("== inputs ==")
    for i in model.graph.input:
        print(" ", i.name, dims_of(i), "dtype", i.type.tensor_type.elem_type)
    print("== outputs ==")
    for o in model.graph.output:
        print(" ", o.name, dims_of(o), "dtype", o.type.tensor_type.elem_type)
    print("== metadata ==")
    for p in model.metadata_props:
        print(" ", p.key, "=", p.value[:200])


if __name__ == "__main__":
    main(sys.argv[1] if len(sys.argv) > 1 else "spikes/models/detector.onnx")
