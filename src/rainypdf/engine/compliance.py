"""PDF/A and accessibility preflight helpers; never claim conformance without a validator."""
from pathlib import Path
import shutil
import subprocess
import pymupdf as fitz


def audit_accessibility(path):
    findings = []
    with fitz.open(path) as doc:
        catalog = doc.pdf_catalog()
        mark_type, mark_value = doc.xref_get_key(catalog, "MarkInfo")
        struct_type, struct_value = doc.xref_get_key(catalog, "StructTreeRoot")
        lang_type, lang_value = doc.xref_get_key(catalog, "Lang")
        if mark_type != "dict" or "/Marked true" not in mark_value:
            findings.append("Баримт marked/tagged PDF гэдгээ зарлаагүй.")
        if struct_type == "null" or not struct_value or struct_value == "null":
            findings.append("Structure Tree байхгүй.")
        if lang_type in ("null", "none") or not lang_value:
            findings.append("Баримтын үндсэн хэл (/Lang) тодорхойгүй.")
        unlabeled = 0
        for page in doc:
            for widget in page.widgets() or ():
                if not (widget.field_label or widget.field_name):
                    unlabeled += 1
        if unlabeled:
            findings.append(f"{unlabeled} маягтын талбарт хүртээмжийн label байхгүй.")
        return {
            "status": "needs_manual_validation",
            "pages": doc.page_count,
            "tagged_markinfo": mark_type == "dict" and "/Marked true" in mark_value,
            "structure_tree": struct_type != "null" and bool(struct_value) and struct_value != "null",
            "document_language": lang_value if lang_type not in ("null", "none") else None,
            "unlabeled_form_fields": unlabeled,
            "findings": findings,
            "notice": "Энэ preflight нь PDF/UA эсвэл WCAG нийцлийг баталгаажуулахгүй.",
        }


def validate_pdfa(path, executable=None, timeout=120):
    """Run veraPDF if installed; return raw validator output for independent review."""
    command = executable or shutil.which("verapdf")
    if not command:
        return {
            "status": "validator_unavailable",
            "conforms": None,
            "message": "veraPDF суулгаагүй тул PDF/A нийцлийг баталгаажуулах боломжгүй.",
        }
    result = subprocess.run(
        [str(command), "--format", "text", str(Path(path).resolve())],
        capture_output=True, text=True, timeout=timeout, check=False,
    )
    return {
        "status": "validator_completed" if result.returncode == 0 else "validation_failed",
        "conforms": None,
        "returncode": result.returncode,
        "stdout": result.stdout[-12000:],
        "stderr": result.stderr[-4000:],
        "notice": "Validator-ийн гаралтыг шалгаж байж нийцлийн дүгнэлт гаргана.",
    }
