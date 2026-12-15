"""Certificate-backed PDF signatures via pyHanko (optional runtime dependency)."""
from pathlib import Path
import pymupdf as fitz

from rainypdf.engine.output import atomic_export
from rainypdf.engine.pdf import validate_pdf


def _pyhanko():
    try:
        from pyhanko.sign import signers
        from pyhanko.sign.fields import SigFieldSpec
        from pyhanko.sign.validation import validate_pdf_signature
        from pyhanko.pdf_utils.incremental_writer import IncrementalPdfFileWriter
        from pyhanko.pdf_utils.reader import PdfFileReader
        return signers, SigFieldSpec, validate_pdf_signature, IncrementalPdfFileWriter, PdfFileReader
    except ImportError as error:
        raise RuntimeError("Сертификаттай гарын үсэгт pyHanko runtime шаардлагатай.") from error


def sign_pdf(input_path, output_path, p12_path, password, field_name="RAINY_Signature",
             reason="", location="", page=0, box=(350, 40, 560, 100)):
    """Sign a PDF using a user-supplied PKCS#12 certificate. Never stores the password."""
    source, target, certificate = map(Path, (input_path, output_path, p12_path))
    if source.resolve() == target.resolve():
        raise ValueError("Гарын үсэгтэй хуулбарыг өөр нэрээр хадгална уу.")
    if not certificate.is_file():
        raise FileNotFoundError("PKCS#12 сертификатын файл олдсонгүй.")
    with fitz.open(source) as doc:
        if not doc.is_pdf or doc.page_count < 1:
            raise ValueError("PDF файл буруу байна.")
        if not 0 <= int(page) < doc.page_count:
            raise IndexError("Гарын үсэг байрлуулах хуудас буруу.")
        page_rect = doc[int(page)].rect
        rect = fitz.Rect(box)
        if rect.is_empty or not page_rect.contains(rect):
            raise ValueError("Гарын үсгийн хүрээ хуудасны дотор байх ёстой.")
    signers, SigFieldSpec, _, IncrementalPdfFileWriter, _ = _pyhanko()
    try:
        signer = signers.SimpleSigner.load_pkcs12(
            pfx_file=str(certificate),
            passphrase=str(password).encode("utf-8"),
        )
    except Exception as error:
        raise ValueError("Сертификат нээж чадсангүй. Файл эсвэл нууц үгийг шалгана уу.") from error
    if signer is None:
        raise ValueError("Сертификатын private key олдсонгүй.")

    def write(temp_path):
        with source.open("rb") as input_stream, temp_path.open("wb") as output_stream:
            writer = IncrementalPdfFileWriter(input_stream)
            metadata = signers.PdfSignatureMetadata(
                field_name=field_name, reason=reason or None, location=location or None
            )
            field = SigFieldSpec(sig_field_name=field_name, on_page=int(page),
                                 box=tuple(float(v) for v in rect))
            signers.PdfSigner(metadata, signer=signer, new_field_spec=field).sign_pdf(
                writer, output=output_stream
            )
    return atomic_export(target, write, validate_pdf, overwrite=False)


def validate_signatures(path):
    """Inspect cryptographic integrity; trust is reported separately and is not assumed."""
    _, _, validate_pdf_signature, _, PdfFileReader = _pyhanko()
    results = []
    with Path(path).open("rb") as stream:
        reader = PdfFileReader(stream)
        for embedded in reader.embedded_signatures:
            try:
                status = validate_pdf_signature(embedded)
                results.append({
                    "field": embedded.field_name,
                    "intact": bool(getattr(status, "intact", False)),
                    "valid": bool(getattr(status, "valid", False)),
                    "trusted": bool(getattr(status, "trusted", False)),
                    "summary": str(status.summary()),
                })
            except Exception as error:
                results.append({"field": embedded.field_name, "intact": False,
                                "valid": False, "trusted": False,
                                "summary": str(error)[:300]})
    return results
