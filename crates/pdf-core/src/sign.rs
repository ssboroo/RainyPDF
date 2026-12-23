use crate::{PdfError, Result};
use flate2::{Compression, write::ZlibEncoder};
use lopdf::{Document, Object, Stream, content::Operation, dictionary};
use serde::{Deserialize, Serialize};
use std::io::Write;
use std::path::Path;

/// Placement box expressed in normalized top-left coordinates (0.0..=1.0).
#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
pub struct NormalizedRect {
    /// Distance from left edge of page (0.0 = left, 1.0 = right)
    pub x: f32,
    /// Distance from top edge of page (0.0 = top, 1.0 = bottom)
    pub y: f32,
    /// Relative width (0.0..=1.0)
    pub width: f32,
    /// Relative height (0.0..=1.0)
    pub height: f32,
}

fn zlib_compress(data: &[u8]) -> Result<Vec<u8>> {
    let mut enc = ZlibEncoder::new(Vec::new(), Compression::default());
    enc.write_all(data)?;
    Ok(enc.finish()?)
}

/// Stamp a transparent RGBA PNG (such as a hand-drawn signature or stamp) onto a PDF page
/// using a genuine PDF `/SMask` soft-mask alpha stream so transparent backgrounds stay transparent.
pub fn stamp_signature_png(
    input: &Path,
    page_1based: u32,
    png_bytes: &[u8],
    rect: NormalizedRect,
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

    let rgba = image::load_from_memory(png_bytes)?.to_rgba8();
    let img_w = rgba.width();
    let img_h = rgba.height();
    if img_w == 0 || img_h == 0 {
        return Err(PdfError::InvalidInput("Signature image is empty".into()));
    }

    let mut rgb_raw = Vec::with_capacity((img_w * img_h * 3) as usize);
    let mut alpha_raw = Vec::with_capacity((img_w * img_h) as usize);
    for px in rgba.pixels() {
        rgb_raw.extend_from_slice(&[px[0], px[1], px[2]]);
        alpha_raw.push(px[3]);
    }

    let rgb_compressed = zlib_compress(&rgb_raw)?;
    let alpha_compressed = zlib_compress(&alpha_raw)?;

    // Soft-mask (Alpha channel) XObject
    let smask_dict = dictionary! {
        "Type" => "XObject",
        "Subtype" => "Image",
        "Width" => img_w as i64,
        "Height" => img_h as i64,
        "ColorSpace" => "DeviceGray",
        "BitsPerComponent" => 8,
        "Filter" => "FlateDecode",
    };
    let smask_id = doc.add_object(Stream::new(smask_dict, alpha_compressed));

    // RGB Image XObject referencing the Soft-Mask
    let img_dict = dictionary! {
        "Type" => "XObject",
        "Subtype" => "Image",
        "Width" => img_w as i64,
        "Height" => img_h as i64,
        "ColorSpace" => "DeviceRGB",
        "BitsPerComponent" => 8,
        "Filter" => "FlateDecode",
        "SMask" => smask_id,
    };
    let img_id = doc.add_object(Stream::new(img_dict, rgb_compressed));
    let img_name = format!("Sig{}", img_id.0);

    crate::annotate::ensure_resource_entry(&mut doc,page_id,b"XObject",img_name.as_bytes(),img_id)?;

    let (page_w, page_h) = crate::placement::size(&doc, page_id);
    let box_w = rect.width.clamp(0.0, 1.0) * page_w;
    let box_h = rect.height.clamp(0.0, 1.0) * page_h;
    // Match the preview's object-fit: contain, centered in the selected box.
    let scale = (box_w / img_w as f32).min(box_h / img_h as f32);
    let (w_pt,h_pt) = (scale * img_w as f32, scale * img_h as f32);
    let x_pt = rect.x * page_w + (box_w - w_pt) * 0.5;
    let y_pt = (1.0 - rect.y) * page_h - (box_h + h_pt) * 0.5;

    let mut content = crate::placement::new_layer();
    content.operations.push(Operation::new("q", vec![]));
    content.operations.push(Operation::new(
        "cm",
        vec![
            w_pt.into(),
            0.into(),
            0.into(),
            h_pt.into(),
            x_pt.into(),
            y_pt.into(),
        ],
    ));
    content.operations.push(Operation::new(
        "Do",
        vec![Object::Name(img_name.into_bytes())],
    ));
    content.operations.push(Operation::new("Q", vec![]));

    crate::placement::append(&mut doc, page_id, content.encode()?)?;

    crate::save_doc_atomic(&mut doc, output)?;
    Ok(())
}
