"""Safe batch operations. Each file is isolated and failures do not stop the queue."""
from pathlib import Path
from collections import Counter

from rainypdf.domain.session import DocumentSession
from rainypdf.engine.compression import compress


def batch_compress(inputs, output_dir):
    sources = [Path(item).resolve() for item in inputs]
    if not sources:
        raise ValueError("Боловсруулах PDF файл сонгоно уу.")
    names = [source.name.casefold() for source in sources]
    duplicates = [name for name, count in Counter(names).items() if count > 1]
    if duplicates:
        raise ValueError("Ижил нэртэй файлуудыг нэг багцад оруулах боломжгүй.")
    folder = Path(output_dir).resolve()
    if any(source.parent == folder for source in sources):
        raise ValueError("Эх файлтай ижил хавтсанд batch export хийхгүй.")
    folder.mkdir(parents=True, exist_ok=True)
    results = []
    for source in sources:
        target = folder / source.name
        try:
            if source.suffix.lower() != ".pdf" or not source.is_file():
                raise ValueError("PDF файл олдсонгүй.")
            session = DocumentSession.open(source)
            summary = compress(session.snapshot(), target)
            results.append({"source": str(source), "output": str(target),
                            "status": "done", "before": summary["before"],
                            "after": summary["after"]})
        except Exception as error:
            target.unlink(missing_ok=True)
            results.append({"source": str(source), "output": str(target),
                            "status": "error", "error": str(error)[:400]})
    return results


def run_batch(inputs, output_dir, operation="compress"):
    if operation != "compress":
        raise ValueError("Одоогоор зөвхөн lossless batch compression дэмжинэ.")
    return batch_compress(inputs, output_dir)
