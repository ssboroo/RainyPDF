use image::{DynamicImage, ImageFormat, Rgba, RgbaImage};
use lopdf::dictionary;
use pdf_core::{
    CompressOptions, CompressPreset, CropMargins, HeaderFooterConfig, ImageExportFormat, NormPoint,
    NormalizedRect, RgbColor, TemplateKind, add_freehand_ink, add_header_footer_bates,
    add_highlight_rect, add_redact_rect, add_stamp, add_sticky_note, add_text_annotation,
    add_watermark, burst_pdf, compare_pdfs, compress_pdf, create_sample_pdf, create_template_pdf,
    crop_pages, delete_pdf_image, docx_to_pdf, edit_text_block_in_place, export_pages_to_images,
    export_to_docx, export_to_html, export_to_markdown, extract_text, fill_form_fields,
    find_and_replace_text, images_to_pdf, insert_blank_page, insert_image_on_page,
    inspect_page_elements, inspect_pdf, list_bookmarks, list_form_fields, merge_pdfs,
    preflight_audit, protect_pdf, render_page_png, replace_pdf_image, rotate_pages,
    sanitize_metadata, search_text, split_pdf, stamp_signature_png, summarize_pdf, unlock_pdf,
    update_metadata,
};
use std::collections::HashMap;
use std::io::{Cursor, Read};
use std::path::PathBuf;

fn temp_dir(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("paperbat_test_{name}_{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

#[test]
fn end_to_end_pdf_pipeline() {
    let dir = temp_dir("e2e");
    let a = dir.join("a.pdf");
    let b = dir.join("b.pdf");
    create_sample_pdf(&a, 2).unwrap();
    create_sample_pdf(&b, 3).unwrap();

    // 1. Inspect
    let meta = inspect_pdf(&a).unwrap();
    assert_eq!(meta.page_count, 2);
    assert_eq!(meta.title.as_deref(), Some("Paperbat Sample Document"));

    // 2. Text extraction
    let text = extract_text(&a, Some(&[1])).unwrap();
    assert!(text.contains("Paperbat Sample"), "extracted text: {text}");

    // 3. Render via pure-Rust hayro
    let rendered = render_page_png(&a, 1, 1.0).unwrap();
    assert!(rendered.png_bytes.starts_with(b"\x89PNG"));
    assert!(rendered.width > 400 && rendered.height > 600);

    // 4. Merge
    let merged = dir.join("merged.pdf");
    let count = merge_pdfs(&[a.clone(), b.clone()], &merged).unwrap();
    assert_eq!(count, 5);
    assert_eq!(inspect_pdf(&merged).unwrap().page_count, 5);
    assert!(render_page_png(&merged, 5, 0.5).is_ok());

    // 5. Split
    let split = dir.join("split.pdf");
    let split_count = split_pdf(&merged, "5, 1-2", &split).unwrap();
    assert_eq!(split_count, 3);
    assert_eq!(inspect_pdf(&split).unwrap().page_count, 3);

    // 6. Rotate
    let rotated = dir.join("rotated.pdf");
    rotate_pages(&split, Some(&[1]), 90, &rotated).unwrap();
    let rot_meta = inspect_pdf(&rotated).unwrap();
    assert_eq!(rot_meta.pages[0].rotation, 90);
    assert!(rot_meta.pages[0].width_pt > rot_meta.pages[0].height_pt);

    // 7. Stamp transparent RGBA signature with /SMask
    let mut sig = RgbaImage::from_pixel(200, 80, Rgba([0, 0, 0, 0]));
    for x in 20..180 {
        sig.put_pixel(x, 40, Rgba([15, 35, 140, 255]));
        sig.put_pixel(x, 41, Rgba([15, 35, 140, 255]));
    }
    let mut sig_png = Vec::new();
    DynamicImage::ImageRgba8(sig)
        .write_to(&mut Cursor::new(&mut sig_png), ImageFormat::Png)
        .unwrap();

    let signed = dir.join("signed.pdf");
    stamp_signature_png(
        &a,
        1,
        &sig_png,
        NormalizedRect {
            x: 0.55,
            y: 0.72,
            width: 0.30,
            height: 0.10,
        },
        &signed,
    )
    .unwrap();
    let signed_render = render_page_png(&signed, 1, 1.0).unwrap();
    assert!(signed_render.png_bytes.starts_with(b"\x89PNG"));

    // 8. Images -> PDF + Compress + Export pages to images
    let photo_path = dir.join("photo.png");
    let mut photo = RgbaImage::new(800, 600);
    for (x, y, px) in photo.enumerate_pixels_mut() {
        *px = Rgba([(x % 256) as u8, (y % 256) as u8, 128, 255]);
    }
    photo.save(&photo_path).unwrap();

    let img_pdf = dir.join("from_images.pdf");
    assert_eq!(images_to_pdf(&[photo_path], &img_pdf).unwrap(), 1);

    let compressed = dir.join("compressed.pdf");
    let report = compress_pdf(
        &img_pdf,
        CompressOptions::from_preset(CompressPreset::Extreme),
        &compressed,
    )
    .unwrap();
    assert!(report.compressed_bytes > 0);
    assert!(inspect_pdf(&compressed).unwrap().page_count == 1);

    let export_dir = dir.join("exported_imgs");
    let exported =
        export_pages_to_images(&a, &export_dir, ImageExportFormat::Png, 96.0, Some(&[1])).unwrap();
    assert_eq!(exported.len(), 1);
    assert!(exported[0].exists());

    // 9. Search text
    let hits = search_text(&a, "Paperbat").unwrap();
    assert_eq!(hits.len(), 2);

    // 10. Annotate: text, highlight, redact, stamp, watermark
    let edited = dir.join("edited.pdf");
    add_text_annotation(
        &a,
        1,
        "Reviewed & Approved",
        0.1,
        0.2,
        14.0,
        RgbColor {
            r: 0.1,
            g: 0.2,
            b: 0.8,
        },
        &edited,
    )
    .unwrap();
    let highlighted = dir.join("highlighted.pdf");
    add_highlight_rect(
        &edited,
        1,
        NormalizedRect {
            x: 0.1,
            y: 0.18,
            width: 0.4,
            height: 0.04,
        },
        RgbColor {
            r: 1.0,
            g: 0.92,
            b: 0.2,
        },
        &highlighted,
    )
    .unwrap();
    let redacted = dir.join("redacted.pdf");
    add_redact_rect(
        &highlighted,
        1,
        NormalizedRect {
            x: 0.1,
            y: 0.3,
            width: 0.3,
            height: 0.05,
        },
        &redacted,
    )
    .unwrap();
    let stamped = dir.join("stamped.pdf");
    add_stamp(
        &redacted,
        1,
        "APPROVED",
        NormalizedRect {
            x: 0.6,
            y: 0.1,
            width: 0.28,
            height: 0.07,
        },
        RgbColor {
            r: 0.1,
            g: 0.6,
            b: 0.25,
        },
        &stamped,
    )
    .unwrap();
    let watermarked = dir.join("watermarked.pdf");
    assert_eq!(
        add_watermark(&stamped, "CONFIDENTIAL", 0.2, 54.0, &watermarked).unwrap(),
        2
    );
    assert!(
        render_page_png(&watermarked, 1, 0.8)
            .unwrap()
            .png_bytes
            .starts_with(b"\x89PNG")
    );

    // 11. AES-256 Protect & Unlock roundtrip
    let locked = dir.join("locked.pdf");
    protect_pdf(&a, "secret123", None, &locked).unwrap();
    assert!(inspect_pdf(&locked).unwrap().encrypted);
    let unlocked = dir.join("unlocked.pdf");
    unlock_pdf(&locked, "secret123", &unlocked).unwrap();
    assert!(!inspect_pdf(&unlocked).unwrap().encrypted);
    assert_eq!(inspect_pdf(&unlocked).unwrap().page_count, 2);

    // 12. Pro tools: sticky note, freehand ink, crop, header/footer/Bates, sanitize, compare, summary, templates
    let noted = dir.join("noted.pdf");
    add_sticky_note(
        &a,
        1,
        "Reviewer",
        "Please verify section 2",
        0.25,
        0.30,
        &noted,
    )
    .unwrap();
    let inked = dir.join("inked.pdf");
    add_freehand_ink(
        &noted,
        1,
        &[vec![
            NormPoint { x: 0.1, y: 0.5 },
            NormPoint { x: 0.3, y: 0.55 },
            NormPoint { x: 0.5, y: 0.48 },
        ]],
        2.5,
        RgbColor {
            r: 0.9,
            g: 0.1,
            b: 0.2,
        },
        &inked,
    )
    .unwrap();
    let cropped = dir.join("cropped.pdf");
    assert_eq!(
        crop_pages(
            &inked,
            CropMargins {
                top: 0.05,
                bottom: 0.05,
                left: 0.05,
                right: 0.05
            },
            None,
            &cropped,
        )
        .unwrap(),
        2
    );
    let bates = dir.join("bates.pdf");
    add_header_footer_bates(
        &cropped,
        &HeaderFooterConfig {
            header_text: Some("PAPERBAT CONFIDENTIAL".into()),
            footer_text: Some("Internal Review".into()),
            include_page_numbers: true,
            bates_prefix: Some("PB-".into()),
            bates_start: 1,
            font_size: 9.0,
        },
        &bates,
    )
    .unwrap();
    let sanitized = dir.join("sanitized.pdf");
    assert!(sanitize_metadata(&bates, &sanitized).unwrap() >= 1);
    assert!(inspect_pdf(&sanitized).unwrap().author.is_none());

    let diff = compare_pdfs(&a, &bates, 1).unwrap();
    assert!(diff.diff_png_bytes.starts_with(b"\x89PNG"));
    assert!(diff.diff_pixel_percent > 0.0);

    let summary = summarize_pdf(&a, 3).unwrap();
    assert!(summary.word_count > 5);
    assert!(!summary.key_points.is_empty());

    let invoice = dir.join("invoice_template.pdf");
    create_template_pdf(TemplateKind::Invoice, &invoice).unwrap();
    assert_eq!(inspect_pdf(&invoice).unwrap().page_count, 1);

    // 13. True IN-PLACE editing: inspect existing text/images, edit text in place, find/replace, replace/delete image
    let editable = inspect_page_elements(&invoice, 1).unwrap();
    assert!(
        editable.text_blocks.len() >= 5,
        "expected parsed text blocks"
    );
    let first_block = &editable.text_blocks[0];
    assert!(first_block.text.contains("INVOICE"));

    let edited_in_place = dir.join("invoice_edited_in_place.pdf");
    edit_text_block_in_place(
        &invoice,
        1,
        first_block.op_index,
        "INVOICE #INV-2026-999 PAID",
        Some(18.0),
        Some(0.12),
        Some(0.08),
        Some(RgbColor {
            r: 0.85,
            g: 0.1,
            b: 0.15,
        }),
        true,
        &edited_in_place,
    )
    .unwrap();
    let edited_text = extract_text(&edited_in_place, Some(&[1])).unwrap();
    assert!(
        edited_text.contains("INV-2026-999 PAID"),
        "got: {edited_text}"
    );
    assert!(
        !edited_text.contains("INV-2026-001"),
        "old text must be removed, got: {edited_text}"
    );
    assert!(
        render_page_png(&edited_in_place, 1, 1.0)
            .unwrap()
            .png_bytes
            .starts_with(b"\x89PNG")
    );
    let edited_elements = inspect_page_elements(&edited_in_place, 1).unwrap();
    let moved_block = edited_elements
        .text_blocks
        .iter()
        .find(|b| b.text.contains("INV-2026-999 PAID"))
        .expect("edited bold colored block must be present");
    assert!(
        (moved_block.x - 0.12).abs() < 0.03,
        "expected moved x ~0.12, got {}",
        moved_block.x
    );

    let fnr_out = dir.join("invoice_fnr.pdf");
    let count_fnr = find_and_replace_text(
        &edited_in_place,
        "$2,350.00",
        "$1,999.00",
        Some(1),
        &fnr_out,
    )
    .unwrap();
    assert_eq!(count_fnr, 1);
    assert!(
        extract_text(&fnr_out, Some(&[1]))
            .unwrap()
            .contains("$1,999.00")
    );

    // Inspect & replace/delete existing embedded image inside img_pdf
    let img_editable = inspect_page_elements(&img_pdf, 1).unwrap();
    assert_eq!(img_editable.image_blocks.len(), 1);
    let img_replaced = dir.join("img_replaced.pdf");
    replace_pdf_image(
        &img_pdf,
        1,
        &img_editable.image_blocks[0].xobject_name,
        &dir.join("photo.png"),
        &img_replaced,
    )
    .unwrap();
    assert!(
        render_page_png(&img_replaced, 1, 0.5)
            .unwrap()
            .png_bytes
            .starts_with(b"\x89PNG")
    );
    let img_deleted = dir.join("img_deleted.pdf");
    delete_pdf_image(
        &img_replaced,
        1,
        img_editable.image_blocks[0].op_index,
        &img_deleted,
    )
    .unwrap();
    assert_eq!(
        inspect_page_elements(&img_deleted, 1)
            .unwrap()
            .image_blocks
            .len(),
        0
    );

    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn v1_exporters_and_pro_tools() {
    let dir = temp_dir("v1_tools");
    let sample = dir.join("sample5.pdf");
    create_sample_pdf(&sample, 5).unwrap();

    // 1. Export to Markdown
    let md_path = dir.join("sample5.md");
    let md_pages = export_to_markdown(&sample, &md_path).unwrap();
    assert_eq!(md_pages, 5);
    let md_content = std::fs::read_to_string(&md_path).unwrap();
    assert!(md_content.starts_with("# Paperbat Sample Document"));
    assert!(md_content.contains("## Page 1"));
    assert!(md_content.contains("## Page 5"));
    assert!(md_content.contains("Paperbat Sample"));

    // 2. Export to HTML
    let html_path = dir.join("sample5.html");
    let html_pages = export_to_html(&sample, &html_path).unwrap();
    assert_eq!(html_pages, 5);
    let html_content = std::fs::read_to_string(&html_path).unwrap();
    assert!(html_content.contains("<!DOCTYPE html>"));
    assert!(html_content.contains("<title>Paperbat Sample Document</title>"));
    assert!(html_content.contains("data-page=\"1\""));
    assert!(html_content.contains("data-page=\"5\""));

    // 3. Export to valid Office Open XML .docx ZIP
    let docx_path = dir.join("sample5.docx");
    let docx_pages = export_to_docx(&sample, &docx_path).unwrap();
    assert_eq!(docx_pages, 5);
    {
        let file = std::fs::File::open(&docx_path).unwrap();
        let mut archive = zip::ZipArchive::new(file).unwrap();
        assert!(archive.by_name("[Content_Types].xml").is_ok());
        assert!(archive.by_name("_rels/.rels").is_ok());
        assert!(archive.by_name("word/_rels/document.xml.rels").is_ok());
        let mut doc_xml = String::new();
        archive
            .by_name("word/document.xml")
            .unwrap()
            .read_to_string(&mut doc_xml)
            .unwrap();
        assert!(doc_xml.contains("<w:document"));
        assert!(doc_xml.contains("Paperbat Sample Document"));
        assert!(doc_xml.contains("Page 1"));
        assert!(doc_xml.contains("<w:br w:type=\"page\"/>"));
    }

    // 4. Preflight audit
    let report = preflight_audit(&sample).unwrap();
    assert_eq!(report.page_count, 5);
    assert!(report.file_size_bytes > 0);
    assert!(!report.encrypted);
    assert!(report.has_metadata);
    assert!(report.font_count >= 1);
    assert!(
        report
            .unembedded_fonts
            .iter()
            .any(|f| f.contains("Helvetica"))
    );
    assert!(report.score > 0 && report.score <= 100);

    let sanitized = dir.join("sanitized_preflight.pdf");
    sanitize_metadata(&sample, &sanitized).unwrap();
    let san_report = preflight_audit(&sanitized).unwrap();
    assert!(!san_report.has_metadata);
    assert!(san_report.score < report.score);

    // 5. Insert blank page at start (0) and in middle (after page 2)
    let with_front_blank = dir.join("blank_front.pdf");
    assert_eq!(insert_blank_page(&sample, 0, &with_front_blank).unwrap(), 6);
    assert_eq!(inspect_pdf(&with_front_blank).unwrap().page_count, 6);
    let page1_text = extract_text(&with_front_blank, Some(&[1])).unwrap();
    assert!(
        page1_text.trim().is_empty(),
        "inserted front page should be blank, got: {page1_text}"
    );
    assert!(
        render_page_png(&with_front_blank, 1, 0.5)
            .unwrap()
            .png_bytes
            .starts_with(b"\x89PNG")
    );

    let with_mid_blank = dir.join("blank_mid.pdf");
    assert_eq!(
        insert_blank_page(&with_front_blank, 2, &with_mid_blank).unwrap(),
        7
    );
    assert_eq!(inspect_pdf(&with_mid_blank).unwrap().page_count, 7);

    // 6. Burst PDF (5 pages in chunks of 2 -> 3 files: 2, 2, 1 pages)
    let burst_dir = dir.join("burst_out");
    let chunks = burst_pdf(&sample, 2, &burst_dir).unwrap();
    assert_eq!(chunks.len(), 3);
    assert_eq!(inspect_pdf(&chunks[0]).unwrap().page_count, 2);
    assert_eq!(inspect_pdf(&chunks[1]).unwrap().page_count, 2);
    assert_eq!(inspect_pdf(&chunks[2]).unwrap().page_count, 1);

    // 7. Insert image on page (both opaque and transparent RGBA with /SMask)
    let opaque_png = dir.join("opaque.png");
    let opaque_img = RgbaImage::from_pixel(120, 80, Rgba([40, 120, 210, 255]));
    opaque_img.save(&opaque_png).unwrap();

    let with_opaque = dir.join("with_opaque.pdf");
    insert_image_on_page(
        &sample,
        1,
        &opaque_png,
        NormalizedRect {
            x: 0.1,
            y: 0.6,
            width: 0.25,
            height: 0.15,
        },
        &with_opaque,
    )
    .unwrap();
    assert_eq!(
        inspect_page_elements(&with_opaque, 1)
            .unwrap()
            .image_blocks
            .len(),
        1
    );
    assert!(
        render_page_png(&with_opaque, 1, 0.7)
            .unwrap()
            .png_bytes
            .starts_with(b"\x89PNG")
    );

    let alpha_png = dir.join("alpha.png");
    let mut alpha_img = RgbaImage::from_pixel(100, 100, Rgba([0, 0, 0, 0]));
    for y in 20..80 {
        for x in 20..80 {
            alpha_img.put_pixel(x, y, Rgba([220, 40, 60, 200]));
        }
    }
    alpha_img.save(&alpha_png).unwrap();

    let with_alpha = dir.join("with_alpha.pdf");
    insert_image_on_page(
        &with_opaque,
        1,
        &alpha_png,
        NormalizedRect {
            x: 0.5,
            y: 0.6,
            width: 0.2,
            height: 0.2,
        },
        &with_alpha,
    )
    .unwrap();
    assert_eq!(
        inspect_page_elements(&with_alpha, 1)
            .unwrap()
            .image_blocks
            .len(),
        2
    );
    assert!(
        render_page_png(&with_alpha, 1, 0.7)
            .unwrap()
            .png_bytes
            .starts_with(b"\x89PNG")
    );

    // Preflight on image PDF detects images
    let img_preflight = preflight_audit(&with_alpha).unwrap();
    assert_eq!(img_preflight.image_count, 2);
    assert!(!img_preflight.low_res_images.is_empty());

    // 8. Bookmarks: empty on sample, and nested /Outlines with cycle safety
    assert!(list_bookmarks(&sample).unwrap().is_empty());
    let bm_pdf = dir.join("with_bookmarks.pdf");
    {
        let mut doc = lopdf::Document::load(&sample).unwrap();
        let pages = doc.get_pages();
        let p1 = pages[&1];
        let p2 = pages[&2];
        let p3 = pages[&3];

        let child_id = doc.add_object(lopdf::dictionary! {
            "Title" => lopdf::Object::string_literal("Section 1.1"),
            "Dest" => vec![lopdf::Object::Reference(p2), lopdf::Object::Name(b"Fit".to_vec())],
        });
        let item2_id = doc.add_object(lopdf::dictionary! {
            "Title" => lopdf::Object::string_literal("Chapter 2"),
            "A" => lopdf::dictionary! {
                "S" => "GoTo",
                "D" => vec![lopdf::Object::Reference(p3), lopdf::Object::Name(b"Fit".to_vec())],
            },
        });
        let item1_id = doc.add_object(lopdf::dictionary! {
            "Title" => lopdf::Object::string_literal("Chapter 1"),
            "Dest" => vec![lopdf::Object::Reference(p1), lopdf::Object::Name(b"Fit".to_vec())],
            "First" => child_id,
            "Last" => child_id,
            "Next" => item2_id,
        });
        let outlines_id = doc.add_object(lopdf::dictionary! {
            "Type" => "Outlines",
            "First" => item1_id,
            "Last" => item2_id,
            "Count" => 3,
        });
        let root_id = doc.trailer.get(b"Root").unwrap().as_reference().unwrap();
        doc.get_object_mut(root_id)
            .unwrap()
            .as_dict_mut()
            .unwrap()
            .set("Outlines", outlines_id);
        let mut f = std::fs::File::create(&bm_pdf).unwrap();
        doc.save_to(&mut f).unwrap();
    }
    let bookmarks = list_bookmarks(&bm_pdf).unwrap();
    assert_eq!(bookmarks.len(), 3);
    assert_eq!(bookmarks[0].title, "Chapter 1");
    assert_eq!(bookmarks[0].page_number, Some(1));
    assert_eq!(bookmarks[0].depth, 0);
    assert_eq!(bookmarks[1].title, "Section 1.1");
    assert_eq!(bookmarks[1].page_number, Some(2));
    assert_eq!(bookmarks[1].depth, 1);
    assert_eq!(bookmarks[2].title, "Chapter 2");
    assert_eq!(bookmarks[2].page_number, Some(3));
    assert_eq!(bookmarks[2].depth, 0);

    // 9. Form fields: empty on sample, then list + fill on AcroForm PDF
    assert!(list_form_fields(&sample).unwrap().is_empty());
    let form_pdf = dir.join("with_forms.pdf");
    {
        let mut doc = lopdf::Document::load(&sample).unwrap();
        let f_name = doc.add_object(lopdf::dictionary! {
            "FT" => "Tx",
            "T" => lopdf::Object::string_literal("full_name"),
            "V" => lopdf::Object::string_literal(""),
        });
        let f_agree = doc.add_object(lopdf::dictionary! {
            "FT" => "Btn",
            "T" => lopdf::Object::string_literal("agree_terms"),
            "V" => "Off",
        });
        let f_locked = doc.add_object(lopdf::dictionary! {
            "FT" => "Tx",
            "T" => lopdf::Object::string_literal("doc_id"),
            "V" => lopdf::Object::string_literal("LOCKED-001"),
            "Ff" => 1,
        });
        let acro_id = doc.add_object(lopdf::dictionary! {
            "Fields" => vec![
                lopdf::Object::Reference(f_name),
                lopdf::Object::Reference(f_agree),
                lopdf::Object::Reference(f_locked),
            ],
        });
        let root_id = doc.trailer.get(b"Root").unwrap().as_reference().unwrap();
        doc.get_object_mut(root_id)
            .unwrap()
            .as_dict_mut()
            .unwrap()
            .set("AcroForm", acro_id);
        let mut f = std::fs::File::create(&form_pdf).unwrap();
        doc.save_to(&mut f).unwrap();
    }

    let fields = list_form_fields(&form_pdf).unwrap();
    assert_eq!(fields.len(), 3);
    assert_eq!(fields[0].name, "full_name");
    assert_eq!(fields[0].field_type, "text");
    assert!(!fields[0].read_only);
    assert_eq!(fields[1].name, "agree_terms");
    assert_eq!(fields[1].field_type, "button");
    assert_eq!(fields[2].name, "doc_id");
    assert!(fields[2].read_only);

    let mut values = HashMap::new();
    values.insert("full_name".to_string(), "Ada Lovelace".to_string());
    values.insert("agree_terms".to_string(), "yes".to_string());
    values.insert("doc_id".to_string(), "HACKED".to_string());

    let filled_pdf = dir.join("filled_forms.pdf");
    let updated = fill_form_fields(&form_pdf, &values, &filled_pdf).unwrap();
    assert_eq!(updated, 2, "read-only field should not be overwritten");

    let after_fields = list_form_fields(&filled_pdf).unwrap();
    assert_eq!(after_fields[0].value, "Ada Lovelace");
    assert_eq!(after_fields[1].value, "Yes");
    assert_eq!(after_fields[2].value, "LOCKED-001");

    // Verify /NeedAppearances true is set on /AcroForm
    let filled_doc = lopdf::Document::load(&filled_pdf).unwrap();
    let root_id = filled_doc
        .trailer
        .get(b"Root")
        .unwrap()
        .as_reference()
        .unwrap();
    let acro_ref = filled_doc
        .get_object(root_id)
        .unwrap()
        .as_dict()
        .unwrap()
        .get(b"AcroForm")
        .unwrap()
        .as_reference()
        .unwrap();
    let need_app = filled_doc
        .get_object(acro_ref)
        .unwrap()
        .as_dict()
        .unwrap()
        .get(b"NeedAppearances")
        .unwrap()
        .as_bool()
        .unwrap();
    assert!(need_app);

    // Verify editable document properties roundtrip (Ctrl+D)
    let meta_pdf = dir.join("meta_updated.pdf");
    update_metadata(
        &filled_pdf,
        Some("Q4 Executive Deck"),
        Some("Paperbat QA"),
        Some("Board Review"),
        Some("quarterly,slides,offline"),
        &meta_pdf,
    )
    .unwrap();
    let meta_info = inspect_pdf(&meta_pdf).unwrap();
    assert_eq!(meta_info.title.as_deref(), Some("Q4 Executive Deck"));
    assert_eq!(meta_info.author.as_deref(), Some("Paperbat QA"));
    assert_eq!(meta_info.subject.as_deref(), Some("Board Review"));

    // Verify TRUE content-stream redaction permanently strips underlying sensitive text
    let secret_pdf = dir.join("secret_src.pdf");
    create_sample_pdf(&secret_pdf, 1).unwrap();
    let with_secret = dir.join("with_secret.pdf");
    add_text_annotation(
        &secret_pdf,
        1,
        "CONFIDENTIAL_SSN_999_88_7777",
        0.10,
        0.45,
        14.0,
        RgbColor {
            r: 0.0,
            g: 0.0,
            b: 0.0,
        },
        &with_secret,
    )
    .unwrap();
    assert!(
        extract_text(&with_secret, Some(&[1]))
            .unwrap()
            .contains("CONFIDENTIAL_SSN_999_88_7777")
    );
    let truly_redacted = dir.join("truly_redacted.pdf");
    add_redact_rect(
        &with_secret,
        1,
        NormalizedRect {
            x: 0.05,
            y: 0.40,
            width: 0.85,
            height: 0.12,
        },
        &truly_redacted,
    )
    .unwrap();
    let after_redact_text = extract_text(&truly_redacted, Some(&[1])).unwrap();
    assert!(
        !after_redact_text.contains("CONFIDENTIAL_SSN_999_88_7777"),
        "Redacted text leaked in PDF content stream: {after_redact_text}"
    );
    // Unrelated text on page 1 outside the redacted band remains intact
    assert!(after_redact_text.contains("Paperbat"));

    // Verify pure-Rust Word (.docx) -> selectable PDF roundtrip
    let word_docx = dir.join("roundtrip.docx");
    export_to_docx(&secret_pdf, &word_docx).unwrap();
    let word_as_pdf = dir.join("word_opened.pdf");
    let word_pages = docx_to_pdf(&word_docx, &word_as_pdf).unwrap();
    assert!(word_pages >= 1);
    let word_text = extract_text(&word_as_pdf, None).unwrap();
    assert!(
        word_text.contains("Paperbat Sample"),
        "Word->PDF text missing: {word_text}"
    );
    let word_elems = inspect_page_elements(&word_as_pdf, 1).unwrap();
    assert!(
        !word_elems.text_blocks.is_empty(),
        "Converted Word PDF must expose selectable text blocks"
    );

    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn kerning_line_merge_exact_widths_and_unified_edit_replace() {
    use lopdf::{
        Document, Object, Stream,
        content::{Content, Operation},
    };

    let dir = temp_dir("kerning_merge");
    let src_pdf = dir.join("kerning_toc.pdf");

    // Build a realistic Word-style PDF page with:
    // 1. Consecutive `Tj` ops without `Td` (`BAB II KAJIAN PUST` + `AKA`)
    // 2. Kerning-split `Tm` runs on one TOC line (`2.1.3 `, `A`, `sesmen `, `A`, `utentik dan `, `A`, `sesmen`)
    //    plus a far-right page number `7` at x=515
    // 3. Faux-bold duplicate draw (`DAFTAR ISI` drawn twice 0.35 pt apart)
    let mut doc = Document::with_version("1.5");
    let pages_id = doc.new_object_id();
    let font_times_id = doc.add_object(dictionary! {
        "Type" => "Font",
        "Subtype" => "Type1",
        "BaseFont" => "Times-Roman",
        "Encoding" => "WinAnsiEncoding",
    });
    let font_times_bold_id = doc.add_object(dictionary! {
        "Type" => "Font",
        "Subtype" => "Type1",
        "BaseFont" => "Times-Bold",
        "Encoding" => "WinAnsiEncoding",
    });
    let resources_id = doc.add_object(dictionary! {
        "Font" => dictionary! {
            "F1" => font_times_id,
            "F2" => font_times_bold_id,
        },
    });

    let ops = vec![
        Operation::new("BT", vec![]),
        // Line 1: Faux-bold duplicate draw of title
        Operation::new("Tf", vec!["F2".into(), 14.into()]),
        Operation::new(
            "Tm",
            vec![
                1.into(),
                0.into(),
                0.into(),
                1.into(),
                240.into(),
                760.into(),
            ],
        ),
        Operation::new("Tj", vec![Object::string_literal("DAFTAR ISI")]),
        Operation::new(
            "Tm",
            vec![
                1.into(),
                0.into(),
                0.into(),
                1.into(),
                240.35.into(),
                760.into(),
            ],
        ),
        Operation::new("Tj", vec![Object::string_literal("DAFTAR ISI")]),
        // Line 2: Two consecutive Tj ops with NO Td/Tm between them (must advance tm and merge!)
        Operation::new("Tf", vec!["F1".into(), 12.into()]),
        Operation::new(
            "Tm",
            vec![
                1.into(),
                0.into(),
                0.into(),
                1.into(),
                100.into(),
                700.into(),
            ],
        ),
        Operation::new("Tj", vec![Object::string_literal("BAB II KAJIAN PUST")]),
        Operation::new("Tj", vec![Object::string_literal("AKA")]),
        // Line 3: Word-style kerning splits + distant right-aligned TOC page number `7`
        Operation::new(
            "Tm",
            vec![
                1.into(),
                0.into(),
                0.into(),
                1.into(),
                115.into(),
                675.into(),
            ],
        ),
        Operation::new("Tj", vec![Object::string_literal("2.1.3")]),
        Operation::new(
            "Tm",
            vec![
                1.into(),
                0.into(),
                0.into(),
                1.into(),
                145.into(),
                675.into(),
            ],
        ),
        Operation::new("Tj", vec![Object::string_literal("A")]),
        Operation::new(
            "Tm",
            vec![
                1.into(),
                0.into(),
                0.into(),
                1.into(),
                153.5.into(),
                675.into(),
            ],
        ),
        Operation::new("Tj", vec![Object::string_literal("sesmen ")]),
        Operation::new(
            "Tm",
            vec![
                1.into(),
                0.into(),
                0.into(),
                1.into(),
                192.into(),
                675.into(),
            ],
        ),
        Operation::new("Tj", vec![Object::string_literal("A")]),
        Operation::new(
            "Tm",
            vec![
                1.into(),
                0.into(),
                0.into(),
                1.into(),
                200.5.into(),
                675.into(),
            ],
        ),
        Operation::new("Tj", vec![Object::string_literal("utentik dan ")]),
        Operation::new(
            "Tm",
            vec![
                1.into(),
                0.into(),
                0.into(),
                1.into(),
                258.into(),
                675.into(),
            ],
        ),
        Operation::new("Tj", vec![Object::string_literal("A")]),
        Operation::new(
            "Tm",
            vec![
                1.into(),
                0.into(),
                0.into(),
                1.into(),
                266.5.into(),
                675.into(),
            ],
        ),
        Operation::new("Tj", vec![Object::string_literal("sesmen Berbasis Proses")]),
        // Distant right column page number `7`
        Operation::new(
            "Tm",
            vec![
                1.into(),
                0.into(),
                0.into(),
                1.into(),
                515.into(),
                675.into(),
            ],
        ),
        Operation::new("Tj", vec![Object::string_literal("7")]),
        Operation::new("ET", vec![]),
    ];

    let content_bytes = Content { operations: ops }.encode().unwrap();
    let content_id = doc.add_object(Stream::new(dictionary! {}, content_bytes));
    let page_id = doc.add_object(dictionary! {
        "Type" => "Page",
        "Parent" => pages_id,
        "MediaBox" => vec![0.into(), 0.into(), 595.into(), 842.into()],
        "Resources" => resources_id,
        "Contents" => content_id,
    });
    doc.objects.insert(
        pages_id,
        Object::Dictionary(dictionary! {
            "Type" => "Pages",
            "Kids" => vec![page_id.into()],
            "Count" => 1,
        }),
    );
    let catalog_id = doc.add_object(dictionary! {
        "Type" => "Catalog",
        "Pages" => pages_id,
    });
    doc.trailer.set("Root", catalog_id);
    doc.save(&src_pdf).unwrap();

    // 1. Inspect: must merge cleanly into 4 non-overlapping blocks (NO double boxes!)
    let inspected = inspect_page_elements(&src_pdf, 1).unwrap();
    let texts: Vec<&str> = inspected
        .text_blocks
        .iter()
        .map(|b| b.text.as_str())
        .collect();
    assert_eq!(
        texts,
        vec![
            "DAFTAR ISI",
            "BAB II KAJIAN PUSTAKA",
            "2.1.3 Asesmen Autentik dan Asesmen Berbasis Proses",
            "7",
        ],
        "unexpected merged blocks: {texts:?}"
    );
    assert!(inspected.text_blocks[0].is_bold);
    assert_eq!(inspected.text_blocks[0].font_family, "serif");
    assert_eq!(inspected.text_blocks[0].op_indices.len(), 2);
    assert_eq!(inspected.text_blocks[1].op_indices.len(), 2);
    assert_eq!(inspected.text_blocks[2].op_indices.len(), 7);
    // Page number `7` must have a tight box (not an oversized 1.2em fallback)
    assert!(
        inspected.text_blocks[3].width * inspected.page_width_pt < 10.0,
        "digit box too wide: {} pt",
        inspected.text_blocks[3].width * inspected.page_width_pt
    );
    // Zero horizontal overlap between TOC title and page number `7`
    assert!(
        inspected.text_blocks[2].x + inspected.text_blocks[2].width < inspected.text_blocks[3].x
    );

    // 2. Edit the merged 7-op TOC line in-place: ALL 7 fragments must be cleanly replaced
    let edited_pdf = dir.join("kerning_edited.pdf");
    edit_text_block_in_place(
        &src_pdf,
        1,
        inspected.text_blocks[2].op_index,
        "2.1.3 Evaluasi Proses Pemrograman",
        None,
        None,
        None,
        None,
        false,
        &edited_pdf,
    )
    .unwrap();
    let after_edit = inspect_page_elements(&edited_pdf, 1).unwrap();
    let edited_texts: Vec<&str> = after_edit
        .text_blocks
        .iter()
        .map(|b| b.text.as_str())
        .collect();
    assert_eq!(
        edited_texts,
        vec![
            "DAFTAR ISI",
            "BAB II KAJIAN PUSTAKA",
            "2.1.3 Evaluasi Proses Pemrograman",
            "7",
        ],
        "leftover fragments after editing merged line: {edited_texts:?}"
    );

    // 3. Find & Replace across kerning-split word ("Asesmen" split as "A" + "sesmen")
    let fnr_pdf = dir.join("kerning_fnr.pdf");
    let replaced_count =
        find_and_replace_text(&src_pdf, "Asesmen", "Evaluasi", Some(1), &fnr_pdf).unwrap();
    assert_eq!(replaced_count, 2);
    let after_fnr = inspect_page_elements(&fnr_pdf, 1).unwrap();
    let fnr_line = after_fnr
        .text_blocks
        .iter()
        .find(|b| b.text.starts_with("2.1.3"))
        .expect("updated TOC line missing");
    assert_eq!(
        fnr_line.text,
        "2.1.3 Evaluasi Autentik dan Evaluasi Berbasis Proses"
    );

    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn rainy_mongolian_roundtrip() {
    let dir = temp_dir("rainy_unicode");
    let a = dir.join("source.pdf");
    let b = dir.join("added.pdf");
    let c = dir.join("edited.pdf");
    let d = dir.join("replaced.pdf");
    create_sample_pdf(&a, 1).unwrap();
    let color = RgbColor { r: 0., g: 0., b: 0. };
    pdf_core::annotate::add_text_annotation_with_font(&a, 1, "Өвөл Үүл Ёс", 0.15, 0.63, 15., color, &b, "RAINY Sans").unwrap();
    let page = inspect_page_elements(&b, 1).unwrap();
    let block = page.text_blocks.iter().find(|t| t.text.contains("Өвөл Үүл Ёс")).expect("Mongolian text must be selectable");
    edit_text_block_in_place(&b, 1, block.op_index, "Монгол Өө Үү Ёё", None, None, None, None, false, &c).unwrap();
    assert!(extract_text(&c,Some(&[1])).unwrap().contains("Монгол Өө Үү Ёё"));
    assert_eq!(find_and_replace_text(&c, "Монгол", "Зүүн", None, &d).unwrap(), 1);
    assert!(extract_text(&d,Some(&[1])).unwrap().contains("Зүүн Өө Үү Ёё"));
    assert!(render_page_png(&d,1,1.).unwrap().width > 400);
}

#[test]
fn overlay_pixels_match_visible_page_after_flips_crops_and_rotation() {
    let dir = temp_dir("overlay");
    let input = dir.join("in.pdf");
    let signed = dir.join("signed.pdf");
    let stamp = dir.join("stamp.pdf");
    let out = dir.join("out.pdf");
    let mut png = Cursor::new(Vec::new());
    RgbaImage::from_fn(60,30,|_,y| if y<15 {Rgba([255,0,0,255])} else {Rgba([0,0,255,255])})
        .write_to(&mut png,ImageFormat::Png).unwrap();
    for rotation in [0,90,180,270] {
        create_sample_pdf(&input,1).unwrap();
        let mut doc = lopdf::Document::load(&input).unwrap();
        let page = doc.get_pages()[&1];
        let dict = doc.get_object_mut(page).unwrap().as_dict_mut().unwrap();
        dict.set("CropBox",vec![30.into(),55.into(),430.into(),655.into()]);
        dict.set("Rotate", rotation);
        doc.change_page_content(page,b"1 0 0 -1 0 842 cm\n".to_vec()).unwrap();
        doc.save(&input).unwrap();
        stamp_signature_png(&input,1,png.get_ref(),NormalizedRect{x:0.1,y:0.1,width:0.3,height:0.2},&signed).unwrap();
        add_stamp(&signed,1,"БАТЛАВ",NormalizedRect{x:0.5,y:0.75,width:0.4,height:0.15},
            RgbColor{r:0.,g:0.8,b:0.},&stamp).unwrap();
        add_watermark(&stamp,"НУУЦ",0.5,50.,&out).unwrap();
        let rendered = render_page_png(&out,1,1.).unwrap();
        let img = image::load_from_memory(&rendered.png_bytes).unwrap().to_rgb8();
        let (w,h) = img.dimensions();
        let pixel = |y:f32| img.get_pixel(w/4,(h as f32*y) as u32).0;
        assert!(pixel(0.18)[0]>220 && pixel(0.18)[2]<50,"{rotation}: {w}x{h} {:?}",pixel(0.18));
        assert!(pixel(0.22)[2]>220 && pixel(0.22)[0]<50,"{rotation}: {:?}",pixel(0.22));
        let mut green = 0;
        let mut gray = 0;
        for (x,y,p) in img.enumerate_pixels() {
            if p[1].saturating_sub(p[0])>60 {
                assert!(y>h*7/10 && x>w*45/100,"stamp at {x},{y}");
                green+=1;
            }
            if y>h/3 && y<h*2/3 && p[0]<220 && p[0]==p[1] { gray+=1; }
        }
        assert!(green>100 && gray>100,"{rotation}: {green} {gray}");
    }
}

#[test]
fn edited_lines_stay_on_their_baseline_with_an_inverted_canvas() {
    let dir = temp_dir("edit_placement");
    let a = dir.join("flip.pdf");
    let b = dir.join("edited.pdf");
    let c = dir.join("replaced.pdf");
    create_sample_pdf(&a,1).unwrap();
    let mut doc = lopdf::Document::load(&a).unwrap();
    let page = doc.get_pages()[&1];
    let font = doc.add_object(dictionary!{"Type"=>"Font","Subtype"=>"Type1","BaseFont"=>"Helvetica"});
    doc.get_object_mut(page).unwrap().as_dict_mut().unwrap().set("Resources",dictionary!{"Font"=>dictionary!{"F1"=>font}});
    doc.change_page_content(page,b"1 0 0 -1 0 842 cm BT /F1 18 Tf 1 0 0 -1 85 144 Tm (Original) Tj ET".to_vec()).unwrap();
    doc.save(&a).unwrap();
    let block = inspect_page_elements(&a,1).unwrap().text_blocks.remove(0);
    edit_text_block_in_place(&a,1,block.op_index,"Edited",None,None,None,None,false,&b).unwrap();
    assert_eq!(find_and_replace_text(&b,"Edited","Монгол",None,&c).unwrap(),1);
    for f in [&b,&c] {
        let line = inspect_page_elements(f,1).unwrap().text_blocks.remove(0);
        assert!((line.pdf_x-block.pdf_x).abs()<0.1 && (line.pdf_y-block.pdf_y).abs()<0.1);
        let rendered = render_page_png(f,1,1.).unwrap();
        let img=image::load_from_memory(&rendered.png_bytes).unwrap().to_rgb8();
        let ink:Vec<_>=img.enumerate_pixels().filter(|(_,_,p)| p[0]<160).collect();
        assert!(ink.len()>40 && ink.iter().all(|(x,y,_)| *x>=80 && *y>110 && *y<155));
    }
}

#[test]
fn drag_edit_uses_visual_coordinates() {
    let dir=temp_dir("drag_text");
    let a=dir.join("a.pdf");
    let b=dir.join("b.pdf");
    let c=dir.join("moved.pdf");
    for angle in [0,90,180,270] {
        create_sample_pdf(&a,1).unwrap();
        let mut doc=lopdf::Document::load(&a).unwrap();
        let id=doc.get_pages()[&1];
        doc.get_object_mut(id).unwrap().as_dict_mut().unwrap().set("Rotate",angle);
        doc.change_page_content(id,b"q Q".to_vec()).unwrap();
        doc.save(&a).unwrap();
        add_text_annotation(&a,1,"Өвөл",0.12,0.2,16.,RgbColor{r:0.,g:0.,b:0.},&b).unwrap();
        let old=inspect_page_elements(&b,1).unwrap().text_blocks.remove(0);
        edit_text_block_in_place(&b,1,old.op_index,"Өвөл",None,Some(0.4),Some(0.6),None,false,&c).unwrap();
        let new=inspect_page_elements(&c,1).unwrap().text_blocks.remove(0);
        assert!((new.x-0.4).abs()<0.01 && (new.y-0.6).abs()<0.01,"angle {angle} x {} y {}",new.x,new.y);
    }
}

#[test]
fn moved_grid_keeps_mongolian_cells() {
    let dir=temp_dir("table");
    let a=dir.join("input.pdf");
    let b=dir.join("grid.pdf");
    create_sample_pdf(&a,1).unwrap();
    let mut cells=vec![String::new();90];
    cells[0]="Өглөө".into();
    cells[89]="Үдэш".into();
    pdf_core::annotate::add_grid(&a,1,NormalizedRect{x:0.13,y:0.2,width:0.76,height:0.62},
        6,cells,12.,"RAINY Sans",&b).unwrap();
    let text=extract_text(&b,Some(&[1])).unwrap();
    assert!(text.contains("Өглөө") && text.contains("Үдэш"));
    assert!(render_page_png(&b,1,1.).is_ok());
}

#[test]
fn paragraph_reflow_only_replaces_selected_lines() {
    let dir=temp_dir("paragraph");
    let a=dir.join("a.pdf");
    let b=dir.join("b.pdf");
    let c=dir.join("c.pdf");
    create_sample_pdf(&a,1).unwrap();
    add_text_annotation(&a,1,"Alpha\nBeta\nGamma",0.1,0.62,14.,RgbColor{r:0.,g:0.,b:0.},&b).unwrap();
    let lines=inspect_page_elements(&b,1).unwrap().text_blocks;
    let idx=|word:&str|lines.iter().find(|t|t.text.contains(word)).unwrap().op_index;
    pdf_core::edit_in_place::edit_paragraph(&b,1,idx("Alpha"),"Эхний мөр\nДараагийн мөр",None,None,None,None,false,&c,"RAINY Sans",&[idx("Beta")]).unwrap();
    let t=extract_text(&c,Some(&[1])).unwrap();
    assert!(t.contains("Эхний мөр") && t.contains("Дараагийн мөр") && t.contains("Gamma") && !t.contains("Beta") && !t.contains("Alpha"));
}

#[test]
fn select_move_resize_delete_stamp_after_reopen() {
    use pdf_core::edit_in_place::change_object;
    let dir=temp_dir("stamp_selection");
    let a=dir.join("a.pdf");
    let b=dir.join("b.pdf");
    let c=dir.join("c.pdf");
    let d=dir.join("d.pdf");
    create_sample_pdf(&a,1).unwrap();
    let r=NormalizedRect{x:0.14,y:0.17,width:0.3,height:0.09};
    add_stamp(&a,1,"БАТЛАВ",r,RgbColor{r:0.,g:0.8,b:0.},&b).unwrap();
    let stamp=|file:&std::path::Path|inspect_page_elements(file,1).unwrap().objects.into_iter().find(|s|s.kind=="Stamp");
    let start=stamp(&b).unwrap();
    let dest=NormalizedRect{x:0.45,y:0.68,width:0.4,height:0.12};
    change_object(&b,1,start.index,Some(dest),&c).unwrap();
    let moved=stamp(&c).unwrap();
    assert!((moved.rect.x-dest.x).abs()<0.002 && (moved.rect.y-dest.y).abs()<0.002 && (moved.rect.width-dest.width).abs()<0.002);
    change_object(&c,1,moved.index,None,&d).unwrap();
    assert!(stamp(&d).is_none());
    assert_eq!(render_page_png(&a,1,1.).unwrap().png_bytes,render_page_png(&d,1,1.).unwrap().png_bytes);
}

#[test]
fn move_grid_and_delete_note() {
    let dir=temp_dir("object_grid");
    let a=dir.join("a.pdf");
    let b=dir.join("b.pdf");
    let c=dir.join("c.pdf");
    let d=dir.join("d.pdf");
    let e=dir.join("e.pdf");
    create_sample_pdf(&a,1).unwrap();
    let mut r=NormalizedRect{x:0.1,y:0.4,width:0.5,height:0.2};
    pdf_core::annotate::add_grid(&a,1,r,2,vec!["Нэг".into(),"Хоёр".into()],12.,"RAINY Sans",&b).unwrap();
    let get=|p:&std::path::Path,kind:&str|inspect_page_elements(p,1).unwrap().objects.into_iter().find(|o|o.kind==kind);
    r.y=0.67;
    pdf_core::edit_in_place::change_object(&b,1,get(&b,"Table").unwrap().index,Some(r),&c).unwrap();
    assert!((get(&c,"Table").unwrap().rect.y-r.y).abs()<0.002);
    add_sticky_note(&c,1,"Note","RAINY",0.2,0.16,&d).unwrap();
    pdf_core::edit_in_place::change_object(&d,1,get(&d,"Note").unwrap().index,None,&e).unwrap();
    assert!(get(&e,"Note").is_none());
    assert!(extract_text(&e,Some(&[1])).unwrap().contains("Хоёр"));
}
