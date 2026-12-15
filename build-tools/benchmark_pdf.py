"""Measure local PDF open, first-page render, text extraction and export latency."""
from pathlib import Path
import argparse
import json
import time
import psutil

from rainypdf.domain.session import DocumentSession
from rainypdf.engine.pdf import PdfEngine


def measure(path):
    source = Path(path).resolve()
    process = psutil.Process()
    before_memory = process.memory_info().rss
    timings = {}
    start = time.perf_counter()
    session = DocumentSession.open(source)
    timings["open_ms"] = round((time.perf_counter() - start) * 1000, 2)

    snapshot = session.snapshot()
    start = time.perf_counter()
    pixmap = PdfEngine.render(snapshot, session.page_ids[0], scale=1)
    timings["first_page_render_ms"] = round((time.perf_counter() - start) * 1000, 2)
    timings["first_page_pixels"] = pixmap.width * pixmap.height

    start = time.perf_counter()
    with PdfEngine.document(snapshot) as doc:
        characters = sum(len(page.get_text("text")) for page in doc)
    timings["text_extract_ms"] = round((time.perf_counter() - start) * 1000, 2)
    timings["text_characters"] = characters

    start = time.perf_counter()
    payload = PdfEngine.materialize(snapshot)
    timings["materialize_ms"] = round((time.perf_counter() - start) * 1000, 2)
    timings["input_bytes"] = len(snapshot.data)
    timings["output_bytes"] = len(payload)
    timings["pages"] = len(session.page_ids)
    timings["rss_delta_bytes"] = process.memory_info().rss - before_memory
    return {"file": source.name, "measurements": timings}


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("pdf", type=Path)
    parser.add_argument("--output", type=Path)
    args = parser.parse_args()
    result = measure(args.pdf)
    rendered = json.dumps(result, ensure_ascii=False, indent=2)
    if args.output:
        args.output.write_text(rendered, encoding="utf-8")
    print(rendered)


if __name__ == "__main__":
    main()
