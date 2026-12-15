import pymupdf as fitz
import pytest

from rainypdf.engine.forms import create_text_field, list_fields, set_field_value
from rainypdf.engine.compare import compare_documents
from rainypdf.engine.batch import run_batch
from rainypdf.domain.session import DocumentSession


def make_pdf(path, text="Original"):
    with fitz.open() as doc:
        page = doc.new_page()
        page.insert_text((72, 72), text)
        doc.save(path)
    return path


def test_acroform_text_field_create_fill_and_roundtrip(tmp_path):
    path = make_pdf(tmp_path / "form.pdf")
    create_text_field(path, "customer_name", 0, (72, 100, 280, 130), value="Бат")
    fields = list_fields(path)
    assert len(fields) == 1
    assert fields[0]["name"] == "customer_name"
    assert fields[0]["value"] == "Бат"
    set_field_value(path, "customer_name", "Сүх")
    assert list_fields(path)[0]["value"] == "Сүх"


def test_acroform_rejects_invalid_geometry_and_unknown_field(tmp_path):
    path = make_pdf(tmp_path / "form.pdf")
    with pytest.raises(ValueError):
        create_text_field(path, "bad", 0, (10, 10, 10, 20))
    with pytest.raises(KeyError):
        set_field_value(path, "missing", "value")


def test_compare_reports_text_changes_without_mutating_sources(tmp_path):
    left = make_pdf(tmp_path / "left.pdf", "Alpha")
    right = make_pdf(tmp_path / "right.pdf", "Beta")
    before_left, before_right = left.read_bytes(), right.read_bytes()
    result = compare_documents(left, right)
    assert result["changed_pages"] == [1]
    assert result["pages"][0]["text_changed"] is True
    assert left.read_bytes() == before_left
    assert right.read_bytes() == before_right


def test_batch_compress_creates_independent_outputs(tmp_path):
    from rainypdf.engine.batch import batch_compress
    source_a = make_pdf(tmp_path / "a.pdf", "A")
    source_b = make_pdf(tmp_path / "b.pdf", "B")
    output = tmp_path / "out"
    result = batch_compress([source_a, source_b], output)
    assert len(result) == 2
    assert all(item["status"] == "done" for item in result)
    assert (output / "a.pdf").exists()
    assert (output / "b.pdf").exists()


def test_batch_rejects_duplicate_output_names(tmp_path):
    from rainypdf.engine.batch import batch_compress
    one = make_pdf(tmp_path / "one.pdf")
    two = make_pdf(tmp_path / "two.pdf")
    one.rename(tmp_path / "same.pdf")
    two.rename(tmp_path / "same2.pdf")
    with pytest.raises(ValueError):
        batch_compress([tmp_path / "same.pdf", tmp_path / "same.pdf"], tmp_path / "out")


def test_signed_pdf_snapshot_cannot_be_exported(pdf, tmp_path):
    from rainypdf.domain.types import SessionSnapshot
    from rainypdf.engine.pdf import PdfEngine
    source = DocumentSession.open(pdf)
    snapshot = SessionSnapshot(source.source, source.data, (), 0, True)
    with pytest.raises(ValueError, match="гарын үсэгтэй"):
        PdfEngine.export(snapshot, tmp_path / "mutated.pdf")


def test_accessibility_preflight_does_not_claim_conformance(tmp_path):
    from rainypdf.engine.compliance import audit_accessibility, validate_pdfa
    path = make_pdf(tmp_path / "plain.pdf")
    report = audit_accessibility(path)
    assert report["status"] == "needs_manual_validation"
    assert "PDF/UA" in report["notice"]
    missing = validate_pdfa(path, executable=None)
    assert missing["conforms"] is None
