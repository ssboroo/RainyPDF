"""AcroForm operations kept independent from the Qt interface."""
from pathlib import Path
import pymupdf as fitz

from rainypdf.engine.output import atomic_export
from rainypdf.engine.pdf import validate_pdf


def _open(path):
    doc = fitz.open(path)
    if not doc.is_pdf or doc.page_count < 1:
        doc.close()
        raise ValueError("PDF файл биш эсвэл хоосон байна.")
    if doc.needs_pass:
        doc.close()
        raise ValueError("Нууц үгтэй PDF маягтыг эхлээд нууц үгээр нээнэ үү.")
    return doc


def list_fields(path):
    """Return AcroForm widgets as safe, serialisable metadata."""
    result = []
    with _open(path) as doc:
        for page_index, page in enumerate(doc):
            for widget in page.widgets() or ():
                result.append({
                    "name": widget.field_name or "",
                    "type": widget.field_type_string or str(widget.field_type),
                    "value": widget.field_value,
                    "page": page_index,
                    "rect": tuple(float(v) for v in widget.rect),
                    "flags": int(widget.field_flags or 0),
                    "label": widget.field_label or "",
                    "choices": list(widget.choice_values or []),
                    "button_states": list((widget.button_states() or {}).get("normal", [])),
                })
    return result


def create_text_field(path, name, page_index, rect, value="", multiline=False,
                      required=False, readonly=False, font_size=11):
    """Create a standard text AcroForm field and atomically replace the PDF."""
    if not isinstance(name, str) or not name.strip():
        raise ValueError("Маягтын талбарын нэр хоосон байж болохгүй.")
    bounds = fitz.Rect(rect)
    if bounds.is_empty or not bounds.is_valid or bounds.width < 8 or bounds.height < 8:
        raise ValueError("Маягтын талбарын хэмжээ буруу.")
    if not 4 <= float(font_size) <= 72:
        raise ValueError("Фонтын хэмжээ 4–72 pt байх ёстой.")

    source = Path(path)
    with _open(source) as doc:
        if not 0 <= int(page_index) < doc.page_count:
            raise IndexError("Хуудасны дугаар буруу.")
        if any((w.field_name or "") == name for p in doc for w in (p.widgets() or ())):
            raise ValueError("Ижил нэртэй маягтын талбар байна.")
        widget = fitz.Widget()
        widget.field_name = name.strip()
        widget.field_type = fitz.PDF_WIDGET_TYPE_TEXT
        widget.field_value = str(value)
        widget.rect = bounds
        widget.text_font = "Helv"
        widget.text_fontsize = float(font_size)
        widget.text_color = (0, 0, 0)
        widget.fill_color = (1, 1, 1)
        widget.border_color = (0.2, 0.35, 0.65)
        widget.border_width = 0.8
        flags = 0
        if multiline:
            flags |= fitz.PDF_TX_FIELD_IS_MULTILINE
        if required:
            flags |= fitz.PDF_FIELD_IS_REQUIRED
        if readonly:
            flags |= fitz.PDF_FIELD_IS_READ_ONLY
        widget.field_flags = flags
        doc[int(page_index)].add_widget(widget)
        data = doc.tobytes(garbage=4, deflate=True)
    return atomic_export(source, lambda target: target.write_bytes(data),
                         validate_pdf, overwrite=True)



def create_checkbox_field(path, name, page_index, rect, checked=False, required=False):
    """Create a single AcroForm checkbox widget."""
    bounds = fitz.Rect(rect)
    if not name or bounds.is_empty or not bounds.is_valid or bounds.width < 8 or bounds.height < 8:
        raise ValueError("Checkbox талбарын нэр эсвэл хэмжээ буруу.")
    source = Path(path)
    with _open(source) as doc:
        if not 0 <= int(page_index) < doc.page_count:
            raise IndexError("Хуудасны дугаар буруу.")
        if any((w.field_name or "") == name for p in doc for w in (p.widgets() or ())):
            raise ValueError("Ижил нэртэй маягтын талбар байна.")
        widget = fitz.Widget()
        widget.field_name = name.strip()
        widget.field_type = fitz.PDF_WIDGET_TYPE_CHECKBOX
        widget.field_value = "Yes" if checked else "Off"
        widget.rect = bounds
        widget.button_caption = "✓"
        widget.border_color = (0.2, 0.35, 0.65)
        widget.fill_color = (1, 1, 1)
        widget.border_width = 0.8
        widget.field_flags = fitz.PDF_FIELD_IS_REQUIRED if required else 0
        doc[int(page_index)].add_widget(widget)
        data = doc.tobytes(garbage=4, deflate=True)
    return atomic_export(source, lambda target: target.write_bytes(data),
                         validate_pdf, overwrite=True)


def create_choice_field(path, name, page_index, rect, options, value=None, editable=False):
    """Create a dropdown AcroForm field with an explicit allowed option set."""
    choices = [str(option) for option in options]
    if not name or len(choices) < 1 or len(set(choices)) != len(choices):
        raise ValueError("Choice талбарын нэр болон сонголтууд буруу.")
    selected = str(value if value is not None else choices[0])
    if selected not in choices:
        raise ValueError("Сонгосон утга зөвшөөрөгдсөн сонголтод алга.")
    bounds = fitz.Rect(rect)
    if bounds.is_empty or not bounds.is_valid or bounds.width < 8 or bounds.height < 8:
        raise ValueError("Choice талбарын хэмжээ буруу.")
    source = Path(path)
    with _open(source) as doc:
        if not 0 <= int(page_index) < doc.page_count:
            raise IndexError("Хуудасны дугаар буруу.")
        if any((w.field_name or "") == name for p in doc for w in (p.widgets() or ())):
            raise ValueError("Ижил нэртэй маягтын талбар байна.")
        widget = fitz.Widget()
        widget.field_name = name.strip()
        widget.field_type = fitz.PDF_WIDGET_TYPE_COMBOBOX
        widget.field_value = selected
        widget.choice_values = choices
        widget.field_flags = fitz.PDF_CH_FIELD_IS_EDIT if editable else fitz.PDF_CH_FIELD_IS_COMBO
        widget.rect = bounds
        widget.text_font = "Helv"
        widget.text_fontsize = 11
        widget.text_color = (0, 0, 0)
        widget.fill_color = (1, 1, 1)
        widget.border_color = (0.2, 0.35, 0.65)
        widget.border_width = 0.8
        doc[int(page_index)].add_widget(widget)
        data = doc.tobytes(garbage=4, deflate=True)
    return atomic_export(source, lambda target: target.write_bytes(data),
                         validate_pdf, overwrite=True)


def set_field_value(path, name, value):
    """Set one uniquely named text/choice field; ambiguous names are rejected."""
    source = Path(path)
    with _open(source) as doc:
        matches = [(page, widget) for page in doc
                   for widget in (page.widgets() or ())
                   if (widget.field_name or "") == name]
        if not matches:
            raise KeyError(f"Маягтын талбар олдсонгүй: {name}")
        if len(matches) != 1:
            raise ValueError("Давхардсан талбарын нэртэй PDF байна.")
        page, widget = matches[0]
        if widget.field_type in (fitz.PDF_WIDGET_TYPE_BUTTON, fitz.PDF_WIDGET_TYPE_CHECKBOX, fitz.PDF_WIDGET_TYPE_RADIOBUTTON):
            allowed = set((widget.button_states() or {}).get('normal', []))
            if str(value) not in allowed:
                raise ValueError('Checkbox-ийн төлөв буруу.')
        elif widget.field_type in (fitz.PDF_WIDGET_TYPE_COMBOBOX, fitz.PDF_WIDGET_TYPE_LISTBOX):
            allowed = set(widget.choice_values or [])
            if str(value) not in allowed and not (widget.field_flags & fitz.PDF_CH_FIELD_IS_EDIT):
                raise ValueError('Сонгосон утга жагсаалтад байхгүй.')
        elif widget.field_type != fitz.PDF_WIDGET_TYPE_TEXT:
            raise ValueError('Энэ талбарын төрлийг бөглөх боломжгүй.')
        widget.field_value = str(value)
        widget.update()
        data = doc.tobytes(garbage=4, deflate=True)
    return atomic_export(source, lambda target: target.write_bytes(data),
                         validate_pdf, overwrite=True)
