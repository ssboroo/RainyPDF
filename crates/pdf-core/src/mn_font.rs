// Subset of DejaVu Sans. Each entry holds a Unicode scalar, glyph ID and
// advance in thousandths of an em. See fonts/LICENSE.txt.
use lopdf::{Document, Object, ObjectId, Stream, StringFormat, dictionary};
use std::collections::BTreeMap;
use std::sync::LazyLock;

static GLYPHS: LazyLock<BTreeMap<u32, (u16, i64)>> = LazyLock::new(|| {
    include_str!("../fonts/glyphs.txt")
        .lines()
        .map(|row| {
            let mut values = row.split_whitespace();
            let scalar = values.next().unwrap().parse().unwrap();
            let gid = values.next().unwrap().parse().unwrap();
            let width = values.next().unwrap().parse().unwrap();
            (scalar, (gid, width))
        })
        .collect()
});

pub fn encode(text: &str) -> Object {
    let bytes = text
        .chars()
        .flat_map(|c| GLYPHS.get(&(c as u32)).unwrap_or(&GLYPHS[&63]).0.to_be_bytes())
        .collect();
    Object::String(bytes, StringFormat::Hexadecimal)
}

pub fn embed(doc: &mut Document) -> ObjectId {
    let bytes = include_bytes!("../fonts/RainySans.ttf");
    let file = doc.add_object(Stream::new(
        dictionary! { "Length1" => bytes.len() as i64 },
        bytes.to_vec(),
    ));
    let descriptor = doc.add_object(dictionary! {
        "Type" => "FontDescriptor", "FontName" => "RAINYP+DejaVuSans",
        "Flags" => 4, "FontBBox" => vec![(-1100).into(), (-500).into(), 1800.into(), 1300.into()],
        "ItalicAngle" => 0, "Ascent" => 928, "Descent" => -236, "CapHeight" => 729,
        "StemV" => 80, "FontFile2" => file,
    });
    let mut widths = Vec::<Object>::new();
    let mut cmap = String::from(
        "/CIDInit /ProcSet findresource begin\n12 dict begin\nbegincmap\n/CIDSystemInfo << /Registry (Adobe) /Ordering (UCS) /Supplement 0 >> def\n/CMapName /RainyUnicode def\n/CMapType 2 def\n1 begincodespacerange\n<0000> <FFFF>\nendcodespacerange\n",
    );
    let mappings: BTreeMap<_, _> = GLYPHS.iter().map(|(&c, &(g, w))| (g, (c, w))).collect();
    let entries: Vec<_> = mappings.into_iter().collect();
    for group in entries.chunks(100) {
        cmap.push_str(&format!("{} beginbfchar\n", group.len()));
        for &(gid, (scalar, width)) in group {
            widths.push(Object::Integer(i64::from(gid)));
            widths.push(Object::Array(vec![Object::Integer(width)]));
            cmap.push_str(&format!("<{gid:04X}> <{scalar:04X}>\n"));
        }
        cmap.push_str("endbfchar\n");
    }
    cmap.push_str("endcmap\nCMapName currentdict /CMap defineresource pop\nend\nend\n");
    let unicode = doc.add_object(Stream::new(dictionary! {}, cmap.into_bytes()));
    let cid = doc.add_object(dictionary! {
        "Type" => "Font", "Subtype" => "CIDFontType2", "BaseFont" => "RAINYP+DejaVuSans",
        "CIDSystemInfo" => dictionary! {
            "Registry" => Object::string_literal("Adobe"),
            "Ordering" => Object::string_literal("Identity"), "Supplement" => 0,
        },
        "FontDescriptor" => descriptor, "CIDToGIDMap" => "Identity", "W" => widths,
    });
    doc.add_object(dictionary! {
        "Type" => "Font", "Subtype" => "Type0", "BaseFont" => "RAINYP+DejaVuSans",
        "Encoding" => "Identity-H", "DescendantFonts" => vec![Object::Reference(cid)],
        "ToUnicode" => unicode,
    })
}

pub fn advance(text: &str) -> f32 {
    text.chars().map(|c| GLYPHS.get(&(c as u32)).unwrap_or(&GLYPHS[&63]).1 as f32 / 1000.).sum()
}
