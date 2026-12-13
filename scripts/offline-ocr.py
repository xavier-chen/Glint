"""Tesseract with private language data and no system-wide installation."""
from pathlib import Path
import os
import sys
import tesserocr

sys.stdout.reconfigure(encoding="utf-8")
with tesserocr.PyTessBaseAPI(path=os.environ["GLINT_DATA"], lang=sys.argv[1], psm=6) as api:
    if sys.argv[2] == "--check":
        print("ready")
    else:
        if sys.argv[2] == "-":
            assert sys.stdin.buffer.readline() == b"P5\n"
            width, height = map(int, sys.stdin.buffer.readline().split())
            assert sys.stdin.buffer.readline() == b"255\n"
            data = sys.stdin.buffer.read()
            if len(data) != width * height:
                raise ValueError("Invalid grayscale image")
            api.SetImageBytes(data, width, height, 1, width)
        else:
            api.SetImageFile(sys.argv[2])
        print(api.GetUTF8Text())
