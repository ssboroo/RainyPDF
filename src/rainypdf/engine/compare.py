"""Deterministic text and raster comparison for two PDF documents."""
from difflib import unified_diff
from pathlib import Path
from io import BytesIO
import pymupdf as fitz
from PIL import Image, ImageChops


def _page_image(page, dpi=96):
    pix = page.get_pixmap(matrix=fitz.Matrix(dpi / 72, dpi / 72), alpha=False)
    return Image.frombytes("RGB", (pix.width, pix.height), pix.samples)


def compare_documents(left_path, right_path, visual_threshold=0.001):
    """Compare page text and rendered appearance without modifying either input."""
    if not 0 <= float(visual_threshold) <= 1:
        raise ValueError("Харааны ялгааны босго 0–1 хооронд байна.")
    pages = []
    changed = []
    with fitz.open(left_path) as left, fitz.open(right_path) as right:
        left_count, right_count = left.page_count, right.page_count
        total = max(left_count, right_count)
        for index in range(total):
            if index >= left_count:
                pages.append({"page": index + 1, "status": "added",
                              "text_changed": True, "visual_difference": 1.0,
                              "diff": []})
                changed.append(index + 1)
                continue
            if index >= right_count:
                pages.append({"page": index + 1, "status": "removed",
                              "text_changed": True, "visual_difference": 1.0,
                              "diff": []})
                changed.append(index + 1)
                continue
            a, b = left[index], right[index]
            text_a, text_b = a.get_text("text"), b.get_text("text")
            diff = list(unified_diff(text_a.splitlines(), text_b.splitlines(),
                                     fromfile="Эх", tofile="Шинэ", lineterm=""))
            image_a, image_b = _page_image(a), _page_image(b)
            if image_a.size != image_b.size:
                image_b = image_b.resize(image_a.size)
            delta = ImageChops.difference(image_a, image_b).convert("L")
            histogram = delta.histogram()
            pixels = image_a.width * image_a.height
            changed_pixels = sum(histogram[2:])
            ratio = changed_pixels / max(pixels, 1)
            text_changed = text_a != text_b
            is_changed = text_changed or ratio > float(visual_threshold)
            if is_changed:
                changed.append(index + 1)
            pages.append({"page": index + 1,
                          "status": "changed" if is_changed else "same",
                          "text_changed": text_changed,
                          "visual_difference": round(ratio, 6),
                          "diff": diff[:500]})
    return {"left_pages": left_count, "right_pages": right_count,
            "changed_pages": changed, "pages": pages}
