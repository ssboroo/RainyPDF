# RAINY PDF — Баримтын туслах

Монгол интерфэйстэй, Windows 10/11 x64 дээр интернэтгүй ажиллах PDF засварлагч.

**Windows 10/11 x64:** [RainyPDF-0.1.0-Setup.exe татах](https://github.com/ssboroo/RainyPDF/releases/download/v0.1.0-build.3/RainyPDF-0.1.0-Setup.exe) · [Шалгалтын тайлан ба дэлгэцийн зураг](https://github.com/ssboroo/RainyPDF/releases/tag/v0.1.0-build.3)

Эхний хувилбар. OCR болон Office хөдөлгүүр суулгацад багтсан; Python, Microsoft Office тусдаа суулгахгүй. [Баталгаажуулалт ба хязгаар](docs/VALIDATION.md).

## Боломжууд
- PDF нээх, хуудас урьдчилан харах, zoom, текст хайх/хуулах.
- AcroForm: текстэн талбар, checkbox, dropdown үүсгэх; текстэн, checkbox болон dropdown талбар бөглөх; маягтын хуулбар хадгалах (туршилтын хувилбар).
- PKCS#12/PFX сертификатаар PDF-д cryptographic signature үүсгэх, гарын үсгийн integrity/validity мэдээлэл шалгах; trust chain-ийн итгэмжлэлийг автоматаар баталгаажуулсан гэж үзэхгүй.
- Хоёр PDF-ийн текст болон дүрслэлийн ялгааг хуудас тус бүрээр харьцуулах.
- Олон PDF-г тусгаар worker process-оор lossless batch compression хийх.
- Монгол текст нэмэх, сонгосон энгийн текст солих, зураг/зурган гарын үсэг оруулах.
- Highlight, underline, strikeout, note, хүрээ, чөлөөт зурлага; өөрийн нэмсэн объект зөөх/устгах.
- Undo/Redo, хуудас эргүүлэх/устгах/хуулбарлах/дараалал солих.
- PDF нэгтгэх/салгах, lossless шахалт, зураг ↔ PDF.
- Жинхэнэ redaction: сонгосон мэдээллийг арилгаж шинэ файл гаргах.
- Монгол/Англи OCR: searchable PDF, таньсан текстийг эх зурагтай харьцуулж засах, TXT/Word экспорт.
- PDF → Word; PDF хүснэгт → Excel, засаж шалгах preview; энгийн хүрээтэй скан хүснэгтийн OCR.
- Word/Excel → PDF, bundled LibreOffice runtime.
- Print preview / Windows хэвлэгч; үнэмлэх/цээж зураг A4 layout.

## QA ба аюулгүй байдал

[Security / production readiness review](docs/SECURITY-PRODUCTION-REVIEW.md). Локал performance хэмжилт: `python build-tools/benchmark_pdf.py input.pdf --output benchmark.json`. Benchmark нь хэмжилтийн хэрэгсэл болохоос урьдчилан баталсан performance SLA биш.

## Хэрэглэх
[Монгол гарын авлага](docs/USER-GUIDE-MN.md). Програмын `Тусламж` цэснээс товч заавар үзнэ.
Баримт сервер рүү илгээгдэхгүй. Эх файлаа дарж бичихгүй; шинэ хуулбар хадгална.

## Бодит хязгаар
Acrobat-ийн бүх боломжийг дуурайсан бүтээгдэхүүн гэж үзэхгүй. AcroForm нь одоогоор text, checkbox, dropdown-ийн үндсэн workflow; radio group, бүрэн form designer, complex JavaScript calculation, reset/flatten болон tab order дэмжлэг хараахан бүрдээгүй. Харьцуулалт нь raster difference болон текстийн өөрчлөлтийн тайлан болохоос Acrobat-ийн semantic review engine биш. Batch processing одоогоор compression үйлдлээр хязгаарлагдана. Certificate signing-д хэрэглэгчийн PKCS#12 сертификат шаардлагатай; итгэмжлэгдсэн CA, OCSP/CRL, trusted timestamp болон jurisdiction-specific e-sign compliance-г тусад нь тохируулж баталгаажуулах шаардлагатай. PDF/A үүсгэх хараахан хэрэгжээгүй; veraPDF байвал зөвхөн external validation ажиллуулна. Accessibility tagging/structure tree засварлах хараахан хэрэгжээгүй бөгөөд одоогийн preflight нь PDF/UA нийцэл батлахгүй. Текст солих нь энгийн сонгож болох хэсэгт; догол мөрийг бүхэлд нь автоматаар reflow хийхгүй. Scan-ийн пиксел дээрх үсгийг Word шиг засахгүй. OCR/Office хөрвүүлэлтийн чанар эх файл, фонт, байрлалаас хамаарна. Зурган гарын үсэг нь сертификаттай тоон гарын үсэг биш. Тоон гарын үсэгтэй PDF-г унших горимоор нээж, гарын үсгийг хүчингүй болгох экспортын өөрчлөлтийг хориглоно.

Хүснэгтийн эхний танилт нь энгийн бүтэцтэй хүснэгтэд чиглэсэн. Муу скан, merged-cell ихтэй хүснэгтийг гараар хянах шаардлагатай. Шахалт бүр файлыг жижигрүүлэхгүй.

## Хөгжүүлэлт
Python 3.12:
```bash
python -m pip install -r requirements-dev.txt
python -m pip install -e .
python -m pytest -q
python -m rainypdf
```
Source OCR/Office тестэд Tesseract mon/eng/osd болон LibreOffice шаардлагатай. End-user installer эдгээрийг хамтад нь агуулна.

Windows build: PowerShell 7, Inno Setup 6; `./build-tools/build_windows.ps1`.
CI нь dependency hash шалгах, test, packaged self-test, суулгах/устгах, GUI зураг, Print-to-PDF зэргийг шалгаад release гаргана. Бодит хэвлэгчийн hardware шалгалтыг Print-to-PDF-тэй адил гэж тооцохгүй.

## Лиценз
GNU AGPL v3. [Third-party notices](THIRD-PARTY-NOTICES.md). [Дизайн](docs/superpowers/specs/2026-10-15-rainy-pdf-design.md) · [Төлөвлөгөө](docs/superpowers/plans/2026-10-15-rainy-pdf.md).
