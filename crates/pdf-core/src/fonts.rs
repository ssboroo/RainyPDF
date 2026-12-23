// Font selection is local to the application. Never accept a font path from a PDF.
use crate::{PdfError, Result};
use fontdb::{Database, Style};
use lopdf::{Document, Object, ObjectId, Stream, StringFormat, dictionary};
use std::{collections::{BTreeMap, BTreeSet}, sync::LazyLock};
use subsetter::{GlyphRemapper, subset};

pub const BUILTIN: &str = "RAINY Sans";
static SYSTEM: LazyLock<Database> = LazyLock::new(|| {
    let mut db = Database::new();
    db.load_system_fonts();
    db
});

pub fn families() -> Vec<String> {
    let mut names = BTreeSet::new();
    for face in SYSTEM.faces() {
        if let Some((name, _)) = face.families.first() {
            names.insert(name.clone());
        }
    }
    std::iter::once(BUILTIN.to_string()).chain(names).collect()
}

pub(crate) struct Prepared {
    pub key: String,
    pub lines: Vec<Object>,
}

fn missing() -> PdfError {
    PdfError::InvalidInput("Энэ фонтоор бичвэрийг бүрэн хадгалах боломжгүй. Өөр фонт сонгоно уу.".into())
}

fn normalize(name: &str) -> String {
    name.chars().filter(|c| c.is_alphanumeric()).flat_map(char::to_lowercase).collect()
}

// Reuse the original resource only if the text survives a complete round-trip.
pub(crate) fn reuse(doc: &Document, page: ObjectId, name: &str, text: &str) -> Option<Prepared> {
    let fonts = doc.get_page_fonts(page).ok()?;
    for (key, font) in fonts {
        let Ok(raw) = font.get(b"BaseFont").and_then(Object::as_name) else { continue };
        let raw = String::from_utf8_lossy(raw);
        if raw.rsplit('+').next() != Some(name) { continue; }
        let Ok(enc) = font.get_font_encoding(doc) else { continue };
        let mut lines = Vec::new();
        for line in text.split('\n') {
            let encoded = Document::encode_text(&enc, line);
            if Document::decode_text(&enc, &encoded).ok().as_deref() != Some(line) {
                return None;
            }
            lines.push(Object::String(encoded, StringFormat::Hexadecimal));
        }
        return Some(Prepared { key: String::from_utf8(key.to_vec()).ok()?, lines });
    }
    None
}

pub(crate) fn prepare(doc: &mut Document, page: ObjectId, text: &str,
    choice: &str, original: &str, family: &str, bold: bool, italic: bool) -> Result<Prepared> {
    let name = normalize(if choice.is_empty() { original } else { choice });
    let mut candidates = Vec::new();
    if choice != BUILTIN {
        let alternatives = match family {
            "serif" => ["timesnewroman", "dejavuserif", "liberationserif"],
            "mono" => ["consolas", "dejavusansmono", "liberationmono"],
            _ => ["arial", "dejavusans", "liberationsans"],
        };
        for f in SYSTEM.faces() {
            let Some((family_name,_)) = f.families.first() else { continue };
            let n = normalize(family_name);
            let style = i32::from((f.weight.0 >= 600) != bold) * 2
                + i32::from((f.style != Style::Normal) != italic);
            let score = if n == name || normalize(&f.post_script_name) == name { 0 }
                else if choice.is_empty() && n.len() >= 4 && name.starts_with(&n) { 1 }
                else if choice.is_empty() && let Some(i) = alternatives.iter().position(|&a| a == n) {
                    10 + i as i32
                } else { continue };
            candidates.push((score * 10 + style, f.id, f.post_script_name.clone()));
        }
        candidates.sort_by_key(|v| v.0);
        for (_, id, ps) in candidates {
            if let Some(Some(font)) = SYSTEM.with_face_data(id, |bytes,index| {
                build(doc, bytes, index, &ps, text)
            }) {
                return attach(doc,page,font);
            }
        }
    }
    if !choice.is_empty() && choice != BUILTIN { return Err(missing()); }
    let font = build(doc, include_bytes!("../fonts/RainySans.ttf"), 0, "DejaVuSans", text)
        .ok_or_else(missing)?;
    attach(doc,page,font)
}

fn attach(doc: &mut Document, page: ObjectId, (id,lines): (ObjectId,Vec<Object>)) -> Result<Prepared> {
    let key = format!("RainyF{}",id.0);
    crate::annotate::ensure_resource_entry(doc,page,b"Font",key.as_bytes(),id)?;
    Ok(Prepared {key,lines})
}

fn build(doc: &mut Document, data: &[u8], index: u32, name: &str, text: &str) -> Option<(ObjectId,Vec<Object>)> {
    use ttf_parser::{Face, Permissions};
    let face = Face::parse(data,index).ok()?;
    if !face.is_subsetting_allowed() || !face.is_outline_embedding_allowed()
        || !matches!(face.permissions(), Some(Permissions::Installable | Permissions::Editable)) {
        return None;
    }
    let cff = face.tables().cff.is_some();
    if !cff && face.tables().glyf.is_none() { return None; }
    let scale = |v: i32| (v as f64 * 1000. / face.units_per_em() as f64).round() as i64;
    let mut remap = GlyphRemapper::new();
    let mut metrics = BTreeMap::new();
    let mut lines = vec![];
    for line in text.split('\n') {
        let mut bytes = vec![];
        for ch in line.trim_end_matches('\r').chars() {
            let ch = if ch == '\t' { ' ' } else { ch };
            let glyph = face.glyph_index(ch)?;
            if glyph.0 == 0 { return None; }
            let cid = remap.remap(glyph.0);
            bytes.extend(cid.to_be_bytes());
            metrics.insert(cid, (ch, scale(i32::from(face.glyph_hor_advance(glyph)?))));
        }
        lines.push(Object::String(bytes,StringFormat::Hexadecimal));
    }
    let bytes = subset(data,index,&remap).ok()?;
    let mut file_dict = dictionary! {};
    if cff { file_dict.set("Subtype", "OpenType"); }
    else { file_dict.set("Length1", bytes.len() as i64); }
    let file = doc.add_object(Stream::new(file_dict,bytes));
    let mut number = file.0;
    let prefix: String = (0..6).map(|_| {let c = (b'A'+(number%26) as u8) as char; number/=26;c}).collect();
    let ps = Object::Name(format!("{prefix}+{name}").into_bytes());
    let b = face.global_bounding_box();
    let bbox = [b.x_min,b.y_min,b.x_max,b.y_max].into_iter().map(|v| Object::Integer(scale(v.into()))).collect();
    let mut desc = dictionary! {
        "Type" => "FontDescriptor", "FontName" => ps.clone(), "Flags" => 4,
        "FontBBox" => Object::Array(bbox), "ItalicAngle" => face.italic_angle(),
        "Ascent" => scale(face.ascender().into()), "Descent" => scale(face.descender().into()),
        "CapHeight" => scale(face.capital_height().unwrap_or(face.ascender()).into()), "StemV" => 80,
    };
    desc.set(if cff {"FontFile3"} else {"FontFile2"},file);
    let descriptor = doc.add_object(desc);
    let mut widths = Vec::<Object>::new();
    let mut cmap = String::from("/CIDInit /ProcSet findresource begin\n12 dict begin\nbegincmap\n/CIDSystemInfo << /Registry (Adobe) /Ordering (UCS) /Supplement 0 >> def\n/CMapName /RainyUnicode def\n/CMapType 2 def\n1 begincodespacerange\n<0000> <FFFF>\nendcodespacerange\n");
    for group in metrics.into_iter().collect::<Vec<_>>().chunks(100) {
        cmap.push_str(&format!("{} beginbfchar\n",group.len()));
        for &(gid,(ch,width)) in group {
            widths.push(Object::Integer(gid.into()));
            widths.push(Object::Array(vec![Object::Integer(width)]));
            let mut buf = [0;2];
            let utf: String = ch.encode_utf16(&mut buf).iter().map(|u|format!("{u:04X}")).collect();
            cmap.push_str(&format!("<{gid:04X}> <{utf}>\n"));
        }
        cmap.push_str("endbfchar\n");
    }
    cmap.push_str("endcmap\nCMapName currentdict /CMap defineresource pop\nend\nend\n");
    let unicode = doc.add_object(Stream::new(dictionary! {},cmap.into_bytes()));
    let mut cid = dictionary! {
        "Type" => "Font", "Subtype" => if cff {"CIDFontType0"} else {"CIDFontType2"}, "BaseFont" => ps.clone(),
        "CIDSystemInfo" => dictionary! { "Registry" => Object::string_literal("Adobe"),
            "Ordering" => Object::string_literal("Identity"), "Supplement" => 0 },
        "FontDescriptor" => descriptor, "W" => widths,
    };
    if !cff { cid.set("CIDToGIDMap", "Identity"); }
    let cid = doc.add_object(cid);
    let id = doc.add_object(dictionary! {
        "Type" => "Font", "Subtype" => "Type0", "BaseFont" => ps,
        "Encoding" => "Identity-H", "DescendantFonts" => vec![Object::Reference(cid)], "ToUnicode" => unicode,
    });
    Some((id,lines))
}
