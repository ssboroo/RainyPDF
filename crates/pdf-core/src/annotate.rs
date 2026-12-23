use crate::{NormalizedRect, PdfError, Result};
use lopdf::{Document, Object, ObjectId, content::Operation, dictionary};
use serde::{Deserialize, Serialize};
use std::path::Path;

#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
pub struct RgbColor {
    /// Red channel 0.0..=1.0
    pub r: f32,
    /// Green channel 0.0..=1.0
    pub g: f32,
    /// Blue channel 0.0..=1.0
    pub b: f32,
}

impl RgbColor {
    pub fn clamp(self) -> Self {
        Self {
            r: self.r.clamp(0.0, 1.0),
            g: self.g.clamp(0.0, 1.0),
            b: self.b.clamp(0.0, 1.0),
        }
    }
}

fn page_dimensions_pt(doc: &Document, page_id: ObjectId) -> (f32, f32) {
    let mut current = Some(page_id);
    for _ in 0..16 {
        let Some(id) = current else { break };
        let Ok(Object::Dictionary(dict)) = doc.get_object(id) else {
            break;
        };
        if let Ok(mb) = dict.get(b"MediaBox") {
            let resolved = match mb {
                Object::Reference(r) => doc.get_object(*r).ok(),
                other => Some(other),
            };
            if let Some(Object::Array(arr)) = resolved
                && arr.len() == 4
            {
                let nums: Vec<f32> = arr
                    .iter()
                    .filter_map(|o| match o {
                        Object::Real(f) => Some(*f as f32),
                        Object::Integer(i) => Some(*i as f32),
                        _ => None,
                    })
                    .collect();
                if nums.len() == 4 {
                    return ((nums[2] - nums[0]).abs(), (nums[3] - nums[1]).abs());
                }
            }
        }
        current = dict.get(b"Parent").ok().and_then(|p| p.as_reference().ok());
    }
    (595.0, 842.0)
}

fn ensure_helvetica_font(doc: &mut Document, page_id: ObjectId, bold: bool) -> Result<String> {
    let base_font = if bold { "Helvetica-Bold" } else { "Helvetica" };
    let font_key = if bold { "PBHelvB" } else { "PBHelv" };

    let font_id = doc.add_object(dictionary! {
        "Type" => "Font",
        "Subtype" => "Type1",
        "BaseFont" => base_font,
    });

    ensure_resource_entry(doc, page_id, b"Font", font_key.as_bytes(), font_id)?;
    Ok(font_key.to_string())
}

fn annotation_font(
    doc: &mut Document,
    page_id: ObjectId,
    unicode: Option<ObjectId>,
    bold: bool,
) -> Result<String> {
    if let Some(id) = unicode {
        let key = format!("Rainy{}", id.0);
        ensure_resource_entry(doc, page_id, b"Font", key.as_bytes(), id)?;
        Ok(key)
    } else {
        ensure_helvetica_font(doc, page_id, bold)
    }
}

fn annotation_text(text: &str, unicode: Option<ObjectId>) -> Object {
    if unicode.is_some() {
        crate::mn_font::encode(text)
    } else {
        Object::string_literal(text)
    }
}

fn ensure_alpha_extgstate(doc: &mut Document, page_id: ObjectId, alpha: f32) -> Result<String> {
    let gs_id = doc.add_object(dictionary! {
        "Type" => "ExtGState",
        "ca" => alpha.clamp(0.05, 1.0),
        "CA" => alpha.clamp(0.05, 1.0),
    });
    let gs_key = format!("PBGS{}", gs_id.0);
    ensure_resource_entry(doc, page_id, b"ExtGState", gs_key.as_bytes(), gs_id)?;
    Ok(gs_key)
}

pub(crate) fn ensure_resource_entry(
    doc: &mut Document,
    page_id: ObjectId,
    category: &[u8],
    name: &[u8],
    target_id: ObjectId,
) -> Result<()> {
    // Resolve or create page's own /Resources dictionary (clone if inherited/indirect so we don't mutate shared dicts unexpectedly)
    let res_obj = {
        let mut node = page_id;
        let mut resources = None;
        for _ in 0..64 {
            let page = doc.get_object(node)?.as_dict()?;
            if let Ok(entry) = page.get(b"Resources") {
                resources = Some(doc.dereference(entry)?.1.as_dict()?.clone());
                break;
            }
            let Ok(parent) = page.get(b"Parent").and_then(Object::as_reference) else { break };
            node = parent;
        }
        resources
    };

    let mut resources = res_obj.unwrap_or_default();
    let mut subdict = match resources.get(category).ok() {
        Some(Object::Reference(r)) => doc
            .get_object(*r)
            .ok()
            .and_then(|o| o.as_dict().ok())
            .cloned()
            .unwrap_or_default(),
        Some(Object::Dictionary(d)) => d.clone(),
        _ => lopdf::Dictionary::new(),
    };

    subdict.set(name, Object::Reference(target_id));
    resources.set(category, Object::Dictionary(subdict));

    if let Ok(page_dict) = doc.get_object_mut(page_id).and_then(|o| o.as_dict_mut()) {
        page_dict.set("Resources", Object::Dictionary(resources));
    }
    Ok(())
}

/// Add free-form text directly onto a PDF page at normalized top-left coordinates (0.0..=1.0).
#[allow(clippy::too_many_arguments)]
pub fn add_text_annotation(
    input: &Path,
    page_1based: u32,
    text: &str,
    x_norm: f32,
    y_norm: f32,
    font_size: f32,
    color: RgbColor,
    output: &Path,
) -> Result<()> {
    add_text_annotation_with_font(input,page_1based,text,x_norm,y_norm,font_size,color,output, "")
}

#[allow(clippy::too_many_arguments)]
pub fn add_text_annotation_with_font(
    input: &Path,
    page_1based: u32,
    text: &str,
    x_norm: f32,
    y_norm: f32,
    font_size: f32,
    color: RgbColor,
    output: &Path,
    choice: &str,
) -> Result<()> {
    if text.trim().is_empty() {
        return Err(PdfError::InvalidInput("Text cannot be empty".into()));
    }
    let mut doc = Document::load(input)?;
    let pages = doc.get_pages();
    let total = pages.len() as u32;
    let Some(&page_id) = pages.get(&page_1based) else {
        return Err(PdfError::PageOutOfRange {
            page: page_1based,
            total,
        });
    };

    let font = crate::fonts::prepare(&mut doc, page_id, text, choice, "", "sans", false, false)?;
    let font_name = font.key;
    let (page_w, page_h) = crate::placement::size(&doc, page_id);
    let size = font_size.clamp(6.0, 96.0);
    let x_pt = x_norm.clamp(0.0, 0.98) * page_w;
    let mut y_pt = (page_h - (y_norm.clamp(0.0, 0.98) * page_h) - size).max(8.0);
    let c = color.clamp();

    let mut content = crate::placement::new_layer();
    content.operations.push(Operation::new("q", vec![]));
    for line in font.lines {
        content.operations.push(Operation::new("BT", vec![]));
        content.operations.push(Operation::new(
            "rg",
            vec![c.r.into(), c.g.into(), c.b.into()],
        ));
        content.operations.push(Operation::new(
            "Tf",
            vec![Object::Name(font_name.as_bytes().to_vec()), size.into()],
        ));
        content
            .operations
            .push(Operation::new("Td", vec![x_pt.into(), y_pt.into()]));
        content
            .operations
            .push(Operation::new("Tj", vec![line]));
        content.operations.push(Operation::new("ET", vec![]));
        y_pt -= size * 1.28;
    }
    content.operations.push(Operation::new("Q", vec![]));

    crate::placement::append(&mut doc, page_id, content.encode()?)?;
    crate::save_doc_atomic(&mut doc, output)?;
    Ok(())
}

/// Add a translucent highlight rectangle over a PDF region (preserves text visibility underneath).
pub fn add_highlight_rect(
    input: &Path,
    page_1based: u32,
    rect: NormalizedRect,
    color: RgbColor,
    output: &Path,
) -> Result<()> {
    let mut doc = Document::load(input)?;
    let pages = doc.get_pages();
    let total = pages.len() as u32;
    let Some(&page_id) = pages.get(&page_1based) else {
        return Err(PdfError::PageOutOfRange {
            page: page_1based,
            total,
        });
    };

    let gs_name = ensure_alpha_extgstate(&mut doc, page_id, 0.35)?;
    let (page_w, page_h) = crate::placement::size(&doc, page_id);
    let w_pt = rect.width.clamp(0.01, 1.0) * page_w;
    let h_pt = rect.height.clamp(0.01, 1.0) * page_h;
    let x_pt = rect.x.clamp(0.0, 1.0) * page_w;
    let y_pt = (page_h - (rect.y.clamp(0.0, 1.0) * page_h) - h_pt).max(0.0);
    let c = color.clamp();

    let mut content = crate::placement::new_layer();
    content.operations.push(Operation::new("q", vec![]));
    content.operations.push(Operation::new(
        "gs",
        vec![Object::Name(gs_name.into_bytes())],
    ));
    content.operations.push(Operation::new(
        "rg",
        vec![c.r.into(), c.g.into(), c.b.into()],
    ));
    content.operations.push(Operation::new(
        "re",
        vec![x_pt.into(), y_pt.into(), w_pt.into(), h_pt.into()],
    ));
    content.operations.push(Operation::new("f", vec![]));
    content.operations.push(Operation::new("Q", vec![]));

    crate::placement::append(&mut doc, page_id, content.encode()?)?;
    crate::save_doc_atomic(&mut doc, output)?;
    Ok(())
}

/// Permanently redact a region on a PDF page:
/// 1. Removes every underlying text (`Tj`/`TJ`/`'`/`"`) and embedded image (`Do`) operator whose
///    bounding box intersects the redaction rectangle so redacted content cannot be copied or extracted.
/// 2. Removes any page annotations (`/Annots`) whose `/Rect` overlaps the redacted region.
/// 3. Burns a solid opaque black redaction box over the area.
pub fn add_redact_rect(
    input: &Path,
    page_1based: u32,
    rect: NormalizedRect,
    output: &Path,
) -> Result<()> {
    let rx0 = rect.x.clamp(0.0, 1.0);
    let ry0 = rect.y.clamp(0.0, 1.0);
    let rw = rect.width.clamp(0.01, 1.0);
    let rh = rect.height.clamp(0.01, 1.0);
    let rx1 = (rx0 + rw).min(1.0);
    let ry1 = (ry0 + rh).min(1.0);
    let pad = 0.002_f32;

    let intersects_norm = |bx: f32, by: f32, bw: f32, bh: f32| -> bool {
        bx <= rx1 + pad && (bx + bw) >= rx0 - pad && by <= ry1 + pad && (by + bh) >= ry0 - pad
    };

    // Identify every text and image drawing operator intersecting the redaction box
    let mut scrub_ops = std::collections::HashSet::<usize>::new();
    if let Ok(elements) = crate::inspect_page_elements(input, page_1based) {
        for tb in &elements.text_blocks {
            if intersects_norm(tb.x, tb.y, tb.width, tb.height) {
                scrub_ops.insert(tb.op_index);
            }
        }
        for ib in &elements.image_blocks {
            if intersects_norm(ib.x, ib.y, ib.width, ib.height) {
                scrub_ops.insert(ib.op_index);
            }
        }
    }

    let mut doc = Document::load(input)?;
    let pages = doc.get_pages();
    let total = pages.len() as u32;
    let Some(&page_id) = pages.get(&page_1based) else {
        return Err(PdfError::PageOutOfRange {
            page: page_1based,
            total,
        });
    };

    let (page_w, page_h) = page_dimensions_pt(&doc, page_id);
    let w_pt = rw * page_w;
    let h_pt = rh * page_h;
    let x_pt = rx0 * page_w;
    let y_pt = (page_h - (ry0 * page_h) - h_pt).max(0.0);

    let mut content = doc.get_and_decode_page_content(page_id)?;
    if !scrub_ops.is_empty() {
        let mut filtered = Vec::with_capacity(content.operations.len() + 6);
        for (idx, op) in content.operations.into_iter().enumerate() {
            if scrub_ops.contains(&idx) {
                // Preserve line advancement for `'` / `"` while permanently deleting the text payload
                if op.operator == "'" || op.operator == "\"" {
                    filtered.push(Operation::new("T*", vec![]));
                }
                continue;
            }
            filtered.push(op);
        }
        content.operations = filtered;
    }

    // Remove overlapping page annotations (/Annots) so sticky notes/links inside the box cannot leak
    let annot_ids_to_keep: Option<Vec<Object>> = {
        let page_dict = doc.get_object(page_id).ok().and_then(|o| o.as_dict().ok());
        page_dict
            .and_then(|d| d.get(b"Annots").ok())
            .and_then(|a| match a {
                Object::Array(arr) => Some(arr.clone()),
                Object::Reference(r) => doc
                    .get_object(*r)
                    .ok()
                    .and_then(|o| o.as_array().ok())
                    .cloned(),
                _ => None,
            })
            .map(|annots| {
                annots
                    .into_iter()
                    .filter(|item| {
                        let dict_opt = match item {
                            Object::Reference(r) => {
                                doc.get_object(*r).ok().and_then(|o| o.as_dict().ok())
                            }
                            Object::Dictionary(d) => Some(d),
                            _ => None,
                        };
                        let Some(adict) = dict_opt else {
                            return true;
                        };
                        let Ok(Object::Array(r_arr)) = adict.get(b"Rect") else {
                            return true;
                        };
                        if r_arr.len() != 4 {
                            return true;
                        }
                        let nums: Vec<f32> = r_arr
                            .iter()
                            .filter_map(|o| match o {
                                Object::Real(f) => Some(*f as f32),
                                Object::Integer(i) => Some(*i as f32),
                                _ => None,
                            })
                            .collect();
                        if nums.len() != 4 {
                            return true;
                        }
                        let ax0 = nums[0].min(nums[2]);
                        let ax1 = nums[0].max(nums[2]);
                        let ay0 = nums[1].min(nums[3]);
                        let ay1 = nums[1].max(nums[3]);
                        let overlaps = ax0 <= (x_pt + w_pt)
                            && ax1 >= x_pt
                            && ay0 <= (y_pt + h_pt)
                            && ay1 >= y_pt;
                        !overlaps
                    })
                    .collect()
            })
    };
    if let Some(kept) = annot_ids_to_keep
        && let Ok(page_dict) = doc.get_object_mut(page_id).and_then(|o| o.as_dict_mut())
    {
        if kept.is_empty() {
            page_dict.remove(b"Annots");
        } else {
            page_dict.set("Annots", Object::Array(kept));
        }
    }

    content.operations.push(Operation::new("q", vec![]));
    content.operations.push(Operation::new(
        "rg",
        vec![0.0.into(), 0.0.into(), 0.0.into()],
    ));
    content.operations.push(Operation::new(
        "re",
        vec![x_pt.into(), y_pt.into(), w_pt.into(), h_pt.into()],
    ));
    content.operations.push(Operation::new("f", vec![]));
    content.operations.push(Operation::new("Q", vec![]));

    doc.change_page_content(page_id, content.encode()?)?;
    crate::save_doc_atomic(&mut doc, output)?;
    Ok(())
}

/// Append a rounded-rectangle vector path centered at `(0, 0)` with half-sizes `(hw, hh)` and corner radius `r`.
fn push_rounded_rect_ops(ops: &mut Vec<Operation>, hw: f32, hh: f32, radius: f32) {
    let r = radius.min(hw * 0.45).min(hh * 0.45).max(0.5);
    let k = r * 0.552_284_7; // Bezier circle approximation constant
    let (x0, x1) = (-hw, hw);
    let (y0, y1) = (-hh, hh);

    ops.push(Operation::new("m", vec![(x0 + r).into(), y0.into()]));
    ops.push(Operation::new("l", vec![(x1 - r).into(), y0.into()]));
    ops.push(Operation::new(
        "c",
        vec![
            (x1 - r + k).into(),
            y0.into(),
            x1.into(),
            (y0 + r - k).into(),
            x1.into(),
            (y0 + r).into(),
        ],
    ));
    ops.push(Operation::new("l", vec![x1.into(), (y1 - r).into()]));
    ops.push(Operation::new(
        "c",
        vec![
            x1.into(),
            (y1 - r + k).into(),
            (x1 - r + k).into(),
            y1.into(),
            (x1 - r).into(),
            y1.into(),
        ],
    ));
    ops.push(Operation::new("l", vec![(x0 + r).into(), y1.into()]));
    ops.push(Operation::new(
        "c",
        vec![
            (x0 + r - k).into(),
            y1.into(),
            x0.into(),
            (y1 - r + k).into(),
            x0.into(),
            (y1 - r).into(),
        ],
    ));
    ops.push(Operation::new("l", vec![x0.into(), (y0 + r).into()]));
    ops.push(Operation::new(
        "c",
        vec![
            x0.into(),
            (y0 + r - k).into(),
            (x0 + r - k).into(),
            y0.into(),
            (x0 + r).into(),
            y0.into(),
        ],
    ));
    ops.push(Operation::new("h", vec![]));
}

/// Append a filled 5-point vector star centered at `(cx, cy)` with outer radius `outer_r`.
fn push_star_ops(ops: &mut Vec<Operation>, cx: f32, cy: f32, outer_r: f32) {
    let inner_r = outer_r * 0.42;
    for i in 0..10 {
        let angle = std::f32::consts::FRAC_PI_2 + (i as f32) * (std::f32::consts::PI / 5.0);
        let r = if i % 2 == 0 { outer_r } else { inner_r };
        let px = cx + r * angle.cos();
        let py = cy + r * angle.sin();
        if i == 0 {
            ops.push(Operation::new("m", vec![px.into(), py.into()]));
        } else {
            ops.push(Operation::new("l", vec![px.into(), py.into()]));
        }
    }
    ops.push(Operation::new("h", vec![]));
    ops.push(Operation::new("f", vec![]));
}

/// Stamp a realistic, hand-tilted double-bordered rubber ink stamp with rounded corners,
/// flanking stars, dynamic footer band, translucent tint, and subtle distressed ink grain.
pub fn add_stamp(
    input: &Path,
    page_1based: u32,
    label: &str,
    rect: NormalizedRect,
    color: RgbColor,
    output: &Path,
) -> Result<()> {
    let clean = label.trim().to_uppercase();
    if clean.is_empty() {
        return Err(PdfError::InvalidInput("Stamp label cannot be empty".into()));
    }
    let mut doc = Document::load(input)?;
    let pages = doc.get_pages();
    let total = pages.len() as u32;
    let Some(&page_id) = pages.get(&page_1based) else {
        return Err(PdfError::PageOutOfRange {
            page: page_1based,
            total,
        });
    };

    let unicode = (!clean.is_ascii()).then(|| crate::mn_font::embed(&mut doc));
    let font_bold = annotation_font(&mut doc, page_id, unicode, true)?;
    let font_reg = ensure_helvetica_font(&mut doc, page_id, false)?;
    let gs_ink = ensure_alpha_extgstate(&mut doc, page_id, 0.86)?;
    let gs_wash = ensure_alpha_extgstate(&mut doc, page_id, 0.08)?;
    let gs_grain = ensure_alpha_extgstate(&mut doc, page_id, 0.42)?;

    let (page_w, page_h) = crate::placement::size(&doc, page_id);
    let bw = rect.width * page_w;
    let bh = rect.height * page_h;
    let cx = rect.x * page_w + bw * 0.5;
    let cy = (1.0 - rect.y) * page_h - bh * 0.5;
    let w_pt = bw.max(118.);
    let h_pt = bh.max(46.);
    let hw = w_pt * 0.5;
    let hh = h_pt * 0.5;
    let c = color.clamp();
    // Keep borders inside the selected box, even for small stamps.
    let cos_a = bw / (w_pt + 3.);
    let sin_a = 0.0_f32;
    let scale_y = bh / (h_pt + 3.);

    // Auto-fit main label inside the inner frame with generous horizontal breathing room
    let inner_hw = (hw - 5.0).max(20.0);
    let inner_hh = (hh - 5.0).max(14.0);
    let max_text_w = inner_hw * 1.56;
    let char_count = clean.chars().count().max(1) as f32;
    let advance = if unicode.is_some() { crate::mn_font::advance(&clean) } else { char_count * 0.70 };
    let max_font_by_w = (max_text_w - char_count * 0.8).max(1.) / advance.max(0.1);
    let font_size = (h_pt * 0.42).min(max_font_by_w).min(26.0);
    let est_text_w = advance * font_size + (char_count-1.) * 0.8;
    let text_x = -est_text_w * 0.5;
    let text_y = -font_size * 0.14;

    let sub_text = "RAINY PDF";
    let sub_size = (h_pt * 0.145).clamp(6.0, 8.5);
    let est_sub_w = sub_text.len() as f32 * (sub_size * 0.56 + 0.6);
    let sub_x = -est_sub_w * 0.5;
    let sub_y = -inner_hh + sub_size * 0.72;
    let rule_y = sub_y + sub_size * 1.15;
    let top_rule_y = inner_hh - sub_size * 0.95;

    let mut content = crate::placement::new_layer();
    let ops = &mut content.operations;

    ops.push(Operation::new("q", vec![]));
    // Transform into stamp local coordinates (origin at center, scaled to fit)
    ops.push(Operation::new(
        "cm",
        vec![
            cos_a.into(),
            sin_a.into(),
            (-sin_a).into(),
            scale_y.into(),
            cx.into(),
            cy.into(),
        ],
    ));

    // 1. Subtle tinted rubber-ink wash fill
    ops.push(Operation::new("q", vec![]));
    ops.push(Operation::new(
        "gs",
        vec![Object::Name(gs_wash.into_bytes())],
    ));
    ops.push(Operation::new(
        "rg",
        vec![c.r.into(), c.g.into(), c.b.into()],
    ));
    push_rounded_rect_ops(ops, hw, hh, 7.5);
    ops.push(Operation::new("f", vec![]));
    ops.push(Operation::new("Q", vec![]));

    // 2. Main translucent rubber ink layer
    ops.push(Operation::new(
        "gs",
        vec![Object::Name(gs_ink.into_bytes())],
    ));
    ops.push(Operation::new(
        "RG",
        vec![c.r.into(), c.g.into(), c.b.into()],
    ));
    ops.push(Operation::new(
        "rg",
        vec![c.r.into(), c.g.into(), c.b.into()],
    ));

    // Outer heavy rounded border (3.0 pt)
    ops.push(Operation::new("w", vec![3.0.into()]));
    push_rounded_rect_ops(ops, hw, hh, 7.5);
    ops.push(Operation::new("S", vec![]));

    // Inner crisp pinstripe rounded border (0.95 pt)
    ops.push(Operation::new("w", vec![0.95.into()]));
    push_rounded_rect_ops(ops, inner_hw, inner_hh, 4.5);
    ops.push(Operation::new("S", vec![]));

    // Top & bottom thin divider rules inside the stamp
    ops.push(Operation::new("w", vec![0.65.into()]));
    let rule_hw = (inner_hw - 6.0).max(10.0);
    ops.push(Operation::new("m", vec![(-rule_hw).into(), rule_y.into()]));
    ops.push(Operation::new("l", vec![rule_hw.into(), rule_y.into()]));
    ops.push(Operation::new(
        "m",
        vec![(-rule_hw).into(), top_rule_y.into()],
    ));
    ops.push(Operation::new("l", vec![rule_hw.into(), top_rule_y.into()]));
    ops.push(Operation::new("S", vec![]));

    // Flanking 5-point stars on left & right if there is horizontal room
    let star_r = (font_size * 0.22).clamp(2.8, 4.8);
    let star_x = (est_text_w * 0.5 + star_r * 2.2).min(inner_hw - star_r * 2.0);
    if star_x > est_text_w * 0.5 + star_r * 1.2 {
        let star_y = text_y + font_size * 0.34;
        push_star_ops(ops, -star_x, star_y, star_r);
        push_star_ops(ops, star_x, star_y, star_r);
    }

    // 3. Bold uppercase main stamp label
    ops.push(Operation::new("BT", vec![]));
    ops.push(Operation::new(
        "Tf",
        vec![
            Object::Name(font_bold.as_bytes().to_vec()),
            font_size.into(),
        ],
    ));
    ops.push(Operation::new("Tc", vec![0.8.into()]));
    ops.push(Operation::new("Td", vec![text_x.into(), text_y.into()]));
    ops.push(Operation::new("Tj", vec![annotation_text(&clean, unicode)]));
    ops.push(Operation::new("ET", vec![]));

    // 4. Lower band subtitle
    ops.push(Operation::new("BT", vec![]));
    ops.push(Operation::new(
        "Tf",
        vec![Object::Name(font_reg.as_bytes().to_vec()), sub_size.into()],
    ));
    ops.push(Operation::new("Tc", vec![0.6.into()]));
    ops.push(Operation::new("Td", vec![sub_x.into(), sub_y.into()]));
    ops.push(Operation::new("Tj", vec![Object::string_literal(sub_text)]));
    ops.push(Operation::new("ET", vec![]));

    // 5. Subtle organic rubber-ink distressed micro-flecks (deterministic LCG, zero external deps)
    ops.push(Operation::new("q", vec![]));
    ops.push(Operation::new(
        "gs",
        vec![Object::Name(gs_grain.into_bytes())],
    ));
    ops.push(Operation::new(
        "rg",
        vec![1.0.into(), 1.0.into(), 1.0.into()],
    ));
    let mut seed: u32 = 0x5A17_9C3D;
    for _ in 0..42 {
        seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        let fx = ((seed >> 16) as f32 / 65535.0) * 2.0 - 1.0;
        seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        let fy = ((seed >> 16) as f32 / 65535.0) * 2.0 - 1.0;
        seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        let fw = 0.7 + ((seed >> 24) as f32 / 255.0) * 1.9;
        let fh = 0.5 + ((seed & 0xFF) as f32 / 255.0) * 1.1;
        ops.push(Operation::new(
            "re",
            vec![(fx * hw).into(), (fy * hh).into(), fw.into(), fh.into()],
        ));
    }
    ops.push(Operation::new("f", vec![]));
    ops.push(Operation::new("Q", vec![]));

    ops.push(Operation::new("Q", vec![]));

    crate::placement::append(&mut doc, page_id, content.encode()?)?;
    crate::save_doc_atomic(&mut doc, output)?;
    Ok(())
}

/// Stamp a centered diagonal watermark across every page of a PDF.
pub fn add_watermark(
    input: &Path,
    text: &str,
    opacity: f32,
    font_size: f32,
    output: &Path,
) -> Result<u32> {
    let clean = text.trim();
    if clean.is_empty() {
        return Err(PdfError::InvalidInput(
            "Watermark text cannot be empty".into(),
        ));
    }
    let mut doc = Document::load(input)?;
    let page_ids: Vec<ObjectId> = doc.get_pages().into_values().collect();
    let count = page_ids.len() as u32;
    let size = font_size.clamp(18.0, 120.0);
    let alpha = opacity.clamp(0.05, 0.8);

    // 45-degree rotation matrix components
    let cos45 = std::f32::consts::FRAC_1_SQRT_2;
    let sin45 = std::f32::consts::FRAC_1_SQRT_2;

    let unicode = (!clean.is_ascii()).then(|| crate::mn_font::embed(&mut doc));
    for page_id in page_ids {
        let font_name = annotation_font(&mut doc, page_id, unicode, true)?;
        let gs_name = ensure_alpha_extgstate(&mut doc, page_id, alpha)?;
        let (page_w, page_h) = crate::placement::size(&doc, page_id);

        let advance = if unicode.is_some() { crate::mn_font::advance(clean) } else { clean.chars().count() as f32 * 0.66 };
        let size = size.min(1.25 * page_w.min(page_h) / (advance + 0.8));
        let approx_w = advance * size;
        let cx = page_w * 0.5 - ((approx_w - size * 0.73) * cos45) * 0.5;
        let cy = page_h * 0.5 - ((approx_w + size * 0.73) * sin45) * 0.5;

        let mut content = crate::placement::new_layer();
        content.operations.push(Operation::new("q", vec![]));
        content.operations.push(Operation::new(
            "gs",
            vec![Object::Name(gs_name.into_bytes())],
        ));
        content.operations.push(Operation::new("BT", vec![]));
        content.operations.push(Operation::new(
            "rg",
            vec![0.45.into(), 0.45.into(), 0.5.into()],
        ));
        content.operations.push(Operation::new(
            "Tf",
            vec![Object::Name(font_name.as_bytes().to_vec()), size.into()],
        ));
        content.operations.push(Operation::new(
            "Tm",
            vec![
                cos45.into(),
                sin45.into(),
                (-sin45).into(),
                cos45.into(),
                cx.into(),
                cy.into(),
            ],
        ));
        content
            .operations
            .push(Operation::new("Tj", vec![annotation_text(clean, unicode)]));
        content.operations.push(Operation::new("ET", vec![]));
        content.operations.push(Operation::new("Q", vec![]));

        crate::placement::append(&mut doc, page_id, content.encode()?)?;
    }

    crate::save_doc_atomic(&mut doc, output)?;
    Ok(count)
}

/// Draw one grid in upright visible-page coordinates. Keep text selectable.
#[allow(clippy::too_many_arguments)]
pub fn add_grid(input:&Path, page:u32, rect:NormalizedRect, cols:usize,
    cells:Vec<String>, size:f32, font:&str, output:&Path) -> Result<()> {
    if !(1..=12).contains(&cols) || cells.is_empty() || cells.len()%cols != 0 || cells.len()/cols>40
        || rect.width<=0. || rect.height<=0. || rect.x<0. || rect.y<0.
        || rect.x+rect.width>1.001 || rect.y+rect.height>1.001 {
        return Err(PdfError::InvalidInput("Invalid table size".into()));
    }
    let rows=cells.len()/cols;
    let mut doc=Document::load(input)?;
    let pages=doc.get_pages();
    let id=*pages.get(&page).ok_or(PdfError::PageOutOfRange{page,total:pages.len() as u32})?;
    let (w,h)=crate::placement::size(&doc,id);
    let (x,y)=(rect.x*w,(1.-rect.y)*h);
    let (cw,ch)=(rect.width*w/cols as f32,rect.height*h/rows as f32);
    let mut layer=crate::placement::new_layer();
    let ops=&mut layer.operations;
    ops.push(Operation::new("BDC",vec![Object::Name(b"RainyTable".to_vec()),Object::Dictionary(dictionary!{
        "Box"=>vec![x.into(),(y-rect.height*h).into(),(x+rect.width*w).into(),y.into()]
    })]));
    ops.push(Operation::new("q",vec![]));
    ops.push(Operation::new("w",vec![0.65.into()]));
    for i in 0..=rows {
        let py=y-i as f32*ch;
        ops.push(Operation::new("m",vec![x.into(),py.into()]));
        ops.push(Operation::new("l",vec![(x+rect.width*w).into(),py.into()]));
    }
    for j in 0..=cols {
        let px=x+j as f32*cw;
        ops.push(Operation::new("m",vec![px.into(),y.into()]));
        ops.push(Operation::new("l",vec![px.into(),(y-rect.height*h).into()]));
    }
    ops.push(Operation::new("S",vec![]));
    let values:Vec<_>=cells.iter().map(|v|v.replace(['\r','\n']," ")).collect();
    if values.iter().any(|s| !s.trim().is_empty()) {
        let face=crate::fonts::prepare(&mut doc,id,&values.join("\n"),font,"","sans",false,false)?;
        for (i,line) in face.lines.into_iter().enumerate() {
            if values[i].is_empty() {continue;}
            let fs=size.min(ch*0.68).min((cw-8.)/(crate::mn_font::advance(&values[i]).max(0.1)*1.08));
            if fs<3. {return Err(PdfError::InvalidInput("Нүдний зай хүрэхгүй байна. Хүснэгтийг томруулна уу.".into()));}
            let px=x+cw*(i%cols) as f32+4.;
            let py=y-ch*((i/cols) as f32+0.5)-fs*0.35;
            ops.push(Operation::new("BT",vec![]));
            ops.push(Operation::new("Tf",vec![Object::Name(face.key.as_bytes().to_vec()),fs.into()]));
            ops.push(Operation::new("Td",vec![px.into(),py.into()]));
            ops.push(Operation::new("Tj",vec![line]));
            ops.push(Operation::new("ET",vec![]));
        }
    }
    ops.push(Operation::new("Q",vec![]));
    ops.push(Operation::new("EMC",vec![]));
    crate::placement::append(&mut doc,id,layer.encode()?)?;
    crate::save_doc_atomic(&mut doc,output)?;
    Ok(())
}
