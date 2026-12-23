#![forbid(unsafe_code)]

use base64::{Engine as _, engine::general_purpose::STANDARD};
use pdf_core::{
    BookmarkItem, CompressOptions, CompressPreset, CompressionReport, CropMargins, FormFieldInfo,
    HeaderFooterConfig, ImageExportFormat, NormPoint, NormalizedRect, PageEditableContent,
    PageTransform, PdfMetadata, PdfSummary, PreflightReport, RgbColor, SearchHit, TemplateKind,
    add_freehand_ink, add_header_footer_bates, add_highlight_rect, add_redact_rect, add_stamp,
    add_sticky_note, add_watermark, burst_pdf, compare_pdfs, compress_pdf,
    create_sample_pdf, create_template_pdf, crop_pages, delete_pdf_image, docx_to_pdf,
    export_pages_to_images, export_to_docx, export_to_html,
    export_to_markdown, extract_text, fill_form_fields, find_and_replace_text, images_to_pdf,
    insert_blank_page, insert_image_on_page, inspect_page_elements, inspect_pdf, list_bookmarks,
    list_form_fields, merge_pdfs, parse_page_ranges, preflight_audit, protect_pdf, render_page_png,
    reorder_and_transform, replace_pdf_image, sanitize_metadata, search_text, split_pdf,
    stamp_signature_png, summarize_pdf, unlock_pdf, update_metadata,
};
use serde::Serialize;
use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::Mutex;
use std::sync::atomic::{AtomicU64, Ordering};
use tauri_plugin_dialog::{DialogExt, MessageDialogButtons};
use std::sync::atomic::AtomicBool;
use tauri::{
    Emitter, Manager, WindowEvent,
    menu::{Menu, MenuItem, PredefinedMenuItem},
    tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent},
};

static TEMP_SEQ: AtomicU64 = AtomicU64::new(1);

struct StartupFiles(Mutex<Vec<String>>);

fn extract_pdf_args(args: &[String]) -> Vec<String> {
    args.iter()
        .skip(1)
        .filter(|a| {
            let lo = a.to_lowercase();
            !a.starts_with('-') && (lo.ends_with(".pdf") || lo.ends_with(".docx"))
        })
        .filter(|a| std::path::Path::new(a).exists())
        .cloned()
        .collect()
}

fn show_main_window(app: &tauri::AppHandle) {
    if let Some(window) = app.get_webview_window("main") {
        let _ = window.show();
        let _ = window.unminimize();
        let _ = window.set_focus();
    }
}

#[tauri::command]
fn cmd_get_startup_files(state: tauri::State<'_, StartupFiles>) -> Vec<String> {
    state
        .0
        .lock()
        .map(|mut guard| std::mem::take(&mut *guard))
        .unwrap_or_default()
}

fn session_temp_dir() -> PathBuf {
    std::env::temp_dir().join(format!("rainypdf-session-{}", std::process::id()))
}

fn cleanup_session_temp() {
    let dir = session_temp_dir();
    if dir.exists() {
        let _ = std::fs::remove_dir_all(&dir);
    }
}

#[tauri::command]
fn cmd_toggle_fullscreen(app: tauri::AppHandle) -> Result<bool, String> {
    if let Some(window) = app.get_webview_window("main") {
        let cur = window.is_fullscreen().unwrap_or(false);
        window.set_fullscreen(!cur).map_err(|e| e.to_string())?;
        Ok(!cur)
    } else {
        Ok(false)
    }
}

#[tauri::command]
async fn cmd_update_metadata(
    input: String,
    title: Option<String>,
    author: Option<String>,
    subject: Option<String>,
    keywords: Option<String>,
    output: String,
) -> Result<(), String> {
    tauri::async_runtime::spawn_blocking(move || {
        update_metadata(
            &PathBuf::from(input),
            title.as_deref(),
            author.as_deref(),
            subject.as_deref(),
            keywords.as_deref(),
            &PathBuf::from(output),
        )
    })
    .await
    .map_err(|e| e.to_string())?
    .map_err(|e| e.to_string())
}

static EDITED: AtomicBool = AtomicBool::new(false);
static PENDING_ORDER: AtomicBool = AtomicBool::new(false);
static ENGLISH: AtomicBool = AtomicBool::new(false);
static CONFIRMING: AtomicBool = AtomicBool::new(false);

#[tauri::command]
fn cmd_edit_state(dirty: Option<bool>, order: Option<bool>, english: Option<bool>) {
    if let Some(value) = dirty { EDITED.store(value, Ordering::Release); }
    if let Some(value) = order { PENDING_ORDER.store(value, Ordering::Release); }
    if let Some(value) = english { ENGLISH.store(value, Ordering::Release); }
}

fn finish_exit(app: &tauri::AppHandle) {
    cleanup_session_temp();
    app.exit(0);
}

#[tauri::command]
fn cmd_quit_app(app: tauri::AppHandle) {
    if !EDITED.load(Ordering::Acquire) && !PENDING_ORDER.load(Ordering::Acquire) {
        finish_exit(&app);
        return;
    }
    if CONFIRMING.swap(true, Ordering::AcqRel) { return; }
    let (question,yes,no) = if ENGLISH.load(Ordering::Acquire) {
        ("Discard unsaved changes and quit?", "Discard and quit", "Cancel")
    } else {
        ("Хадгалаагүй өөрчлөлтүүд устах болно. Програмаас гарах уу?", "Хадгалахгүй гарах", "Болих")
    };
    let handle = app.clone();
    app.dialog().message(question).title("RAINY PDF")
        .buttons(MessageDialogButtons::OkCancelCustom(yes.into(),no.into()))
        .show(move |discard| {
            if discard { finish_exit(&handle); }
            else { CONFIRMING.store(false, Ordering::Release); }
        });
}

#[derive(Serialize)]
struct RenderedPageDto {
    page_number: u32,
    width: u32,
    height: u32,
    data_url: String,
}

#[derive(Serialize)]
struct CompareReportDto {
    page_number: u32,
    pages_a: u32,
    pages_b: u32,
    diff_pixel_percent: f32,
    diff_data_url: String,
    added_lines: Vec<String>,
    removed_lines: Vec<String>,
}

#[tauri::command]
fn cmd_create_temp_output(prefix: String) -> Result<String, String> {
    let dir = session_temp_dir();
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    let seq = TEMP_SEQ.fetch_add(1, Ordering::Relaxed);
    let safe_prefix: String = prefix
        .chars()
        .filter(|c| c.is_ascii_alphanumeric() || *c == '-' || *c == '_')
        .take(24)
        .collect();
    let name = format!(
        "{}_{}_{}.pdf",
        if safe_prefix.is_empty() {
            "edit"
        } else {
            &safe_prefix
        },
        std::process::id(),
        seq
    );
    Ok(dir.join(name).to_string_lossy().to_string())
}

#[tauri::command]
async fn cmd_copy_file(from: String, to: String) -> Result<(), String> {
    tauri::async_runtime::spawn_blocking(move || {
        let src = PathBuf::from(&from);
        let dst = PathBuf::from(&to);
        if src == dst {
            return Ok(());
        }
        let is_pdf = |p: &std::path::Path| {
            p.extension()
                .and_then(|e| e.to_str())
                .is_some_and(|e| e.eq_ignore_ascii_case("pdf"))
        };
        if !is_pdf(&src) || !is_pdf(&dst) {
            return Err("Only .pdf files may be saved through cmd_copy_file".to_string());
        }
        let parent = dst
            .parent()
            .ok_or_else(|| "Destination path has no parent directory".to_string())?;
        let tmp = parent.join(format!(
            ".rainypdf-save-{}-{}.tmp",
            std::process::id(),
            TEMP_SEQ.fetch_add(1, Ordering::Relaxed)
        ));
        std::fs::copy(&src, &tmp).map_err(|e| e.to_string())?;
        if let Err(err) = std::fs::rename(&tmp, &dst) {
            let _ = std::fs::remove_file(&tmp);
            return Err(err.to_string());
        }
        Ok(())
    })
    .await
    .map_err(|e| e.to_string())?
}

#[tauri::command]
async fn cmd_inspect_pdf(path: String) -> Result<PdfMetadata, String> {
    tauri::async_runtime::spawn_blocking(move || inspect_pdf(&PathBuf::from(path)))
        .await
        .map_err(|e| e.to_string())?
        .map_err(|e| e.to_string())
}

#[tauri::command]
async fn cmd_render_page(path: String, page: u32, scale: f32) -> Result<RenderedPageDto, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let rendered = render_page_png(&PathBuf::from(path), page, scale)?;
        let data_url = format!(
            "data:image/png;base64,{}",
            STANDARD.encode(&rendered.png_bytes)
        );
        Ok::<_, pdf_core::PdfError>(RenderedPageDto {
            page_number: rendered.page_number,
            width: rendered.width,
            height: rendered.height,
            data_url,
        })
    })
    .await
    .map_err(|e| e.to_string())?
    .map_err(|e| e.to_string())
}

#[tauri::command]
async fn cmd_extract_text(path: String, pages: Option<String>) -> Result<String, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let pb = PathBuf::from(&path);
        let selected = match pages {
            Some(spec) if !spec.trim().is_empty() => {
                let meta = inspect_pdf(&pb)?;
                Some(parse_page_ranges(&spec, meta.page_count)?)
            }
            _ => None,
        };
        extract_text(&pb, selected.as_deref())
    })
    .await
    .map_err(|e| e.to_string())?
    .map_err(|e| e.to_string())
}

#[tauri::command]
async fn cmd_search_text(path: String, query: String) -> Result<Vec<SearchHit>, String> {
    tauri::async_runtime::spawn_blocking(move || search_text(&PathBuf::from(path), &query))
        .await
        .map_err(|e| e.to_string())?
        .map_err(|e| e.to_string())
}

#[tauri::command]
async fn cmd_merge_pdfs(inputs: Vec<String>, output: String) -> Result<u32, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let paths: Vec<PathBuf> = inputs.into_iter().map(PathBuf::from).collect();
        merge_pdfs(&paths, &PathBuf::from(output))
    })
    .await
    .map_err(|e| e.to_string())?
    .map_err(|e| e.to_string())
}

#[tauri::command]
async fn cmd_split_pdf(input: String, pages: String, output: String) -> Result<u32, String> {
    tauri::async_runtime::spawn_blocking(move || {
        split_pdf(&PathBuf::from(input), &pages, &PathBuf::from(output))
    })
    .await
    .map_err(|e| e.to_string())?
    .map_err(|e| e.to_string())
}

#[tauri::command]
async fn cmd_save_organized(
    input: String,
    transforms: Vec<PageTransform>,
    output: String,
) -> Result<u32, String> {
    tauri::async_runtime::spawn_blocking(move || {
        reorder_and_transform(&PathBuf::from(input), &transforms, &PathBuf::from(output))
    })
    .await
    .map_err(|e| e.to_string())?
    .map_err(|e| e.to_string())
}

#[tauri::command]
async fn cmd_compress_pdf(
    input: String,
    preset: CompressPreset,
    output: String,
) -> Result<CompressionReport, String> {
    tauri::async_runtime::spawn_blocking(move || {
        compress_pdf(
            &PathBuf::from(input),
            CompressOptions::from_preset(preset),
            &PathBuf::from(output),
        )
    })
    .await
    .map_err(|e| e.to_string())?
    .map_err(|e| e.to_string())
}

#[tauri::command]
async fn cmd_stamp_signature(
    input: String,
    page: u32,
    signature_png_base64: String,
    rect: NormalizedRect,
    output: String,
) -> Result<(), String> {
    tauri::async_runtime::spawn_blocking(move || {
        let raw_b64 = signature_png_base64
            .split_once(',')
            .map(|(_, b)| b)
            .unwrap_or(&signature_png_base64);
        let png_bytes = STANDARD
            .decode(raw_b64)
            .map_err(|e| pdf_core::PdfError::InvalidInput(format!("Invalid PNG base64: {e}")))?;
        stamp_signature_png(
            &PathBuf::from(input),
            page,
            &png_bytes,
            rect,
            &PathBuf::from(output),
        )
    })
    .await
    .map_err(|e| e.to_string())?
    .map_err(|e| e.to_string())
}

#[tauri::command]
async fn cmd_font_families() -> Result<Vec<String>, String> {
    tauri::async_runtime::spawn_blocking(pdf_core::fonts::families)
        .await
        .map_err(|e| e.to_string())
}

#[tauri::command]
#[allow(clippy::too_many_arguments)]
async fn cmd_add_text(
    input: String,
    page: u32,
    text: String,
    x: f32,
    y: f32,
    font_size: f32,
    color: RgbColor,
    output: String,
    font: Option<String>,
) -> Result<(), String> {
    tauri::async_runtime::spawn_blocking(move || {
        pdf_core::annotate::add_text_annotation_with_font(
            &PathBuf::from(input),
            page,
            &text,
            x,
            y,
            font_size,
            color,
            &PathBuf::from(output),
            font.as_deref().unwrap_or_default(),
        )
    })
    .await
    .map_err(|e| e.to_string())?
    .map_err(|e| e.to_string())
}

#[tauri::command]
async fn cmd_add_highlight(
    input: String,
    page: u32,
    rect: NormalizedRect,
    color: RgbColor,
    output: String,
) -> Result<(), String> {
    tauri::async_runtime::spawn_blocking(move || {
        add_highlight_rect(
            &PathBuf::from(input),
            page,
            rect,
            color,
            &PathBuf::from(output),
        )
    })
    .await
    .map_err(|e| e.to_string())?
    .map_err(|e| e.to_string())
}

#[tauri::command]
async fn cmd_add_redact(
    input: String,
    page: u32,
    rect: NormalizedRect,
    output: String,
) -> Result<(), String> {
    tauri::async_runtime::spawn_blocking(move || {
        add_redact_rect(&PathBuf::from(input), page, rect, &PathBuf::from(output))
    })
    .await
    .map_err(|e| e.to_string())?
    .map_err(|e| e.to_string())
}

#[tauri::command]
async fn cmd_add_stamp(
    input: String,
    page: u32,
    label: String,
    rect: NormalizedRect,
    color: RgbColor,
    output: String,
) -> Result<(), String> {
    tauri::async_runtime::spawn_blocking(move || {
        add_stamp(
            &PathBuf::from(input),
            page,
            &label,
            rect,
            color,
            &PathBuf::from(output),
        )
    })
    .await
    .map_err(|e| e.to_string())?
    .map_err(|e| e.to_string())
}

#[tauri::command]
async fn cmd_add_watermark(
    input: String,
    text: String,
    opacity: f32,
    font_size: f32,
    output: String,
) -> Result<u32, String> {
    tauri::async_runtime::spawn_blocking(move || {
        add_watermark(
            &PathBuf::from(input),
            &text,
            opacity,
            font_size,
            &PathBuf::from(output),
        )
    })
    .await
    .map_err(|e| e.to_string())?
    .map_err(|e| e.to_string())
}

#[tauri::command]
#[allow(clippy::too_many_arguments)]
async fn cmd_add_sticky_note(
    input: String,
    page: u32,
    author: String,
    comment: String,
    x: f32,
    y: f32,
    output: String,
) -> Result<(), String> {
    tauri::async_runtime::spawn_blocking(move || {
        add_sticky_note(
            &PathBuf::from(input),
            page,
            &author,
            &comment,
            x,
            y,
            &PathBuf::from(output),
        )
    })
    .await
    .map_err(|e| e.to_string())?
    .map_err(|e| e.to_string())
}

#[tauri::command]
async fn cmd_add_freehand_ink(
    input: String,
    page: u32,
    strokes: Vec<Vec<NormPoint>>,
    stroke_width: f32,
    color: RgbColor,
    output: String,
) -> Result<(), String> {
    tauri::async_runtime::spawn_blocking(move || {
        add_freehand_ink(
            &PathBuf::from(input),
            page,
            &strokes,
            stroke_width,
            color,
            &PathBuf::from(output),
        )
    })
    .await
    .map_err(|e| e.to_string())?
    .map_err(|e| e.to_string())
}

#[tauri::command]
async fn cmd_crop_pages(
    input: String,
    margins: CropMargins,
    output: String,
) -> Result<u32, String> {
    tauri::async_runtime::spawn_blocking(move || {
        crop_pages(&PathBuf::from(input), margins, None, &PathBuf::from(output))
    })
    .await
    .map_err(|e| e.to_string())?
    .map_err(|e| e.to_string())
}

#[tauri::command]
async fn cmd_add_header_footer_bates(
    input: String,
    config: HeaderFooterConfig,
    output: String,
) -> Result<u32, String> {
    tauri::async_runtime::spawn_blocking(move || {
        add_header_footer_bates(&PathBuf::from(input), &config, &PathBuf::from(output))
    })
    .await
    .map_err(|e| e.to_string())?
    .map_err(|e| e.to_string())
}

#[tauri::command]
async fn cmd_sanitize_metadata(input: String, output: String) -> Result<u32, String> {
    tauri::async_runtime::spawn_blocking(move || {
        sanitize_metadata(&PathBuf::from(input), &PathBuf::from(output))
    })
    .await
    .map_err(|e| e.to_string())?
    .map_err(|e| e.to_string())
}

#[tauri::command]
async fn cmd_compare_pdfs(
    path_a: String,
    path_b: String,
    page: u32,
) -> Result<CompareReportDto, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let rep = compare_pdfs(&PathBuf::from(path_a), &PathBuf::from(path_b), page)?;
        Ok::<_, pdf_core::PdfError>(CompareReportDto {
            page_number: rep.page_number,
            pages_a: rep.pages_a,
            pages_b: rep.pages_b,
            diff_pixel_percent: rep.diff_pixel_percent,
            diff_data_url: format!(
                "data:image/png;base64,{}",
                STANDARD.encode(&rep.diff_png_bytes)
            ),
            added_lines: rep.added_lines,
            removed_lines: rep.removed_lines,
        })
    })
    .await
    .map_err(|e| e.to_string())?
    .map_err(|e| e.to_string())
}

#[tauri::command]
async fn cmd_summarize_pdf(path: String, max_points: usize) -> Result<PdfSummary, String> {
    tauri::async_runtime::spawn_blocking(move || summarize_pdf(&PathBuf::from(path), max_points))
        .await
        .map_err(|e| e.to_string())?
        .map_err(|e| e.to_string())
}

#[tauri::command]
async fn cmd_create_template_pdf(kind: TemplateKind) -> Result<String, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let slug = match kind {
            TemplateKind::Invoice => "invoice",
            TemplateKind::Resume => "resume",
            TemplateKind::MeetingNotes => "meeting-notes",
            TemplateKind::Flyer => "flyer",
        };
        let out = std::env::temp_dir().join(format!("rainypdf-template-{slug}.pdf"));
        create_template_pdf(kind, &out)?;
        Ok::<_, pdf_core::PdfError>(out.to_string_lossy().to_string())
    })
    .await
    .map_err(|e| e.to_string())?
    .map_err(|e| e.to_string())
}

#[tauri::command]
async fn cmd_protect_pdf(input: String, password: String, output: String) -> Result<(), String> {
    tauri::async_runtime::spawn_blocking(move || {
        protect_pdf(
            &PathBuf::from(input),
            &password,
            None,
            &PathBuf::from(output),
        )
    })
    .await
    .map_err(|e| e.to_string())?
    .map_err(|e| e.to_string())
}

#[tauri::command]
async fn cmd_unlock_pdf(input: String, password: String, output: String) -> Result<(), String> {
    tauri::async_runtime::spawn_blocking(move || {
        unlock_pdf(&PathBuf::from(input), &password, &PathBuf::from(output))
    })
    .await
    .map_err(|e| e.to_string())?
    .map_err(|e| e.to_string())
}

#[tauri::command]
async fn cmd_images_to_pdf(images: Vec<String>, output: String) -> Result<u32, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let paths: Vec<PathBuf> = images.into_iter().map(PathBuf::from).collect();
        images_to_pdf(&paths, &PathBuf::from(output))
    })
    .await
    .map_err(|e| e.to_string())?
    .map_err(|e| e.to_string())
}

#[tauri::command]
async fn cmd_export_images(
    input: String,
    output_dir: String,
    format: ImageExportFormat,
    dpi: f32,
    pages: Option<String>,
) -> Result<Vec<String>, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let pb = PathBuf::from(&input);
        let selected = match pages {
            Some(spec) if !spec.trim().is_empty() => {
                let meta = inspect_pdf(&pb)?;
                Some(parse_page_ranges(&spec, meta.page_count)?)
            }
            _ => None,
        };
        let written = export_pages_to_images(
            &pb,
            &PathBuf::from(output_dir),
            format,
            dpi,
            selected.as_deref(),
        )?;
        Ok::<_, pdf_core::PdfError>(
            written
                .into_iter()
                .map(|p| p.to_string_lossy().to_string())
                .collect(),
        )
    })
    .await
    .map_err(|e| e.to_string())?
    .map_err(|e| e.to_string())
}

#[tauri::command]
async fn cmd_export_docx(input: String, output: String) -> Result<usize, String> {
    tauri::async_runtime::spawn_blocking(move || {
        export_to_docx(&PathBuf::from(input), &PathBuf::from(output))
    })
    .await
    .map_err(|e| e.to_string())?
    .map_err(|e| e.to_string())
}

#[tauri::command]
async fn cmd_export_markdown(input: String, output: String) -> Result<usize, String> {
    tauri::async_runtime::spawn_blocking(move || {
        export_to_markdown(&PathBuf::from(input), &PathBuf::from(output))
    })
    .await
    .map_err(|e| e.to_string())?
    .map_err(|e| e.to_string())
}

#[tauri::command]
async fn cmd_export_html(input: String, output: String) -> Result<usize, String> {
    tauri::async_runtime::spawn_blocking(move || {
        export_to_html(&PathBuf::from(input), &PathBuf::from(output))
    })
    .await
    .map_err(|e| e.to_string())?
    .map_err(|e| e.to_string())
}

#[tauri::command]
async fn cmd_list_bookmarks(path: String) -> Result<Vec<BookmarkItem>, String> {
    tauri::async_runtime::spawn_blocking(move || list_bookmarks(&PathBuf::from(path)))
        .await
        .map_err(|e| e.to_string())?
        .map_err(|e| e.to_string())
}

#[tauri::command]
async fn cmd_list_form_fields(path: String) -> Result<Vec<FormFieldInfo>, String> {
    tauri::async_runtime::spawn_blocking(move || list_form_fields(&PathBuf::from(path)))
        .await
        .map_err(|e| e.to_string())?
        .map_err(|e| e.to_string())
}

#[tauri::command]
async fn cmd_fill_form_fields(
    input: String,
    values: HashMap<String, String>,
    output: String,
) -> Result<usize, String> {
    tauri::async_runtime::spawn_blocking(move || {
        fill_form_fields(&PathBuf::from(input), &values, &PathBuf::from(output))
    })
    .await
    .map_err(|e| e.to_string())?
    .map_err(|e| e.to_string())
}

#[tauri::command]
async fn cmd_preflight_audit(path: String) -> Result<PreflightReport, String> {
    tauri::async_runtime::spawn_blocking(move || preflight_audit(&PathBuf::from(path)))
        .await
        .map_err(|e| e.to_string())?
        .map_err(|e| e.to_string())
}

#[tauri::command]
async fn cmd_insert_blank_page(
    input: String,
    after_page: u32,
    output: String,
) -> Result<u32, String> {
    tauri::async_runtime::spawn_blocking(move || {
        insert_blank_page(&PathBuf::from(input), after_page, &PathBuf::from(output))
    })
    .await
    .map_err(|e| e.to_string())?
    .map_err(|e| e.to_string())
}

#[tauri::command]
async fn cmd_burst_pdf(
    input: String,
    pages_per_chunk: u32,
    output_dir: String,
) -> Result<Vec<String>, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let files = burst_pdf(
            &PathBuf::from(input),
            pages_per_chunk,
            &PathBuf::from(output_dir),
        )?;
        Ok::<_, pdf_core::PdfError>(
            files
                .into_iter()
                .map(|p| p.to_string_lossy().to_string())
                .collect(),
        )
    })
    .await
    .map_err(|e| e.to_string())?
    .map_err(|e| e.to_string())
}

#[tauri::command]
async fn cmd_insert_image_on_page(
    input: String,
    page: u32,
    image_path: String,
    rect: NormalizedRect,
    output: String,
) -> Result<(), String> {
    tauri::async_runtime::spawn_blocking(move || {
        insert_image_on_page(
            &PathBuf::from(input),
            page,
            &PathBuf::from(image_path),
            rect,
            &PathBuf::from(output),
        )
    })
    .await
    .map_err(|e| e.to_string())?
    .map_err(|e| e.to_string())
}

#[tauri::command]
async fn cmd_inspect_page_elements(path: String, page: u32) -> Result<PageEditableContent, String> {
    tauri::async_runtime::spawn_blocking(move || inspect_page_elements(&PathBuf::from(path), page))
        .await
        .map_err(|e| e.to_string())?
        .map_err(|e| e.to_string())
}

#[tauri::command]
#[allow(clippy::too_many_arguments)]
async fn cmd_edit_text_block(
    input: String,
    page: u32,
    op_index: usize,
    new_text: String,
    new_font_size: Option<f32>,
    new_x_norm: Option<f32>,
    new_y_norm: Option<f32>,
    new_color: Option<RgbColor>,
    bold: bool,
    output: String,
    font: Option<String>,
    additional: Vec<usize>,
) -> Result<(), String> {
    tauri::async_runtime::spawn_blocking(move || {
        pdf_core::edit_in_place::edit_paragraph(
            &PathBuf::from(input),
            page,
            op_index,
            &new_text,
            new_font_size,
            new_x_norm,
            new_y_norm,
            new_color,
            bold,
            &PathBuf::from(output),
            font.as_deref().unwrap_or_default(),
            &additional,
        )
    })
    .await
    .map_err(|e| e.to_string())?
    .map_err(|e| e.to_string())
}

#[tauri::command]
async fn cmd_find_replace_text(
    input: String,
    find: String,
    replace: String,
    page: Option<u32>,
    output: String,
) -> Result<usize, String> {
    tauri::async_runtime::spawn_blocking(move || {
        find_and_replace_text(
            &PathBuf::from(input),
            &find,
            &replace,
            page,
            &PathBuf::from(output),
        )
    })
    .await
    .map_err(|e| e.to_string())?
    .map_err(|e| e.to_string())
}

#[tauri::command]
async fn cmd_replace_pdf_image(
    input: String,
    page: u32,
    xobject_name: String,
    new_image_path: String,
    output: String,
) -> Result<(), String> {
    tauri::async_runtime::spawn_blocking(move || {
        replace_pdf_image(
            &PathBuf::from(input),
            page,
            &xobject_name,
            &PathBuf::from(new_image_path),
            &PathBuf::from(output),
        )
    })
    .await
    .map_err(|e| e.to_string())?
    .map_err(|e| e.to_string())
}

#[tauri::command]
async fn cmd_delete_pdf_image(
    input: String,
    page: u32,
    op_index: usize,
    output: String,
) -> Result<(), String> {
    tauri::async_runtime::spawn_blocking(move || {
        delete_pdf_image(
            &PathBuf::from(input),
            page,
            op_index,
            &PathBuf::from(output),
        )
    })
    .await
    .map_err(|e| e.to_string())?
    .map_err(|e| e.to_string())
}

#[tauri::command]
async fn cmd_docx_to_pdf(input: String, output: String) -> Result<u32, String> {
    tauri::async_runtime::spawn_blocking(move || {
        docx_to_pdf(&PathBuf::from(input), &PathBuf::from(output))
    })
    .await
    .map_err(|e| e.to_string())?
    .map_err(|e| e.to_string())
}

#[tauri::command]
async fn cmd_create_sample_pdf() -> Result<String, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let out = std::env::temp_dir().join("rainypdf-sample-document.pdf");
        create_sample_pdf(&out, 4)?;
        Ok::<_, pdf_core::PdfError>(out.to_string_lossy().to_string())
    })
    .await
    .map_err(|e| e.to_string())?
    .map_err(|e| e.to_string())
}

static STARTED: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

fn expand_workspace(window: tauri::WebviewWindow) {
    if STARTED.swap(true, Ordering::AcqRel) { return; }
    let (width, height) = window.current_monitor().ok().flatten().map(|monitor| {
        let size = monitor.size().to_logical::<f64>(monitor.scale_factor());
        ((size.width * 0.9).clamp(640., 1380.), (size.height * 0.86).clamp(450., 890.))
    }).unwrap_or((1100., 700.));
    let _ = window.set_decorations(true);
    let _ = window.set_resizable(true);
    let _ = window.set_size(tauri::LogicalSize::new(width, height));
    let _ = window.set_min_size(Some(tauri::LogicalSize::new(width.min(900.), height.min(580.))));
    let _ = window.center();
}

#[tauri::command]
fn cmd_ui_ready(window: tauri::WebviewWindow, english: bool) {
    if !STARTED.load(Ordering::Acquire) {
        let splash = window.clone();
        std::thread::spawn(move || {
            std::thread::sleep(std::time::Duration::from_millis(1100));
            expand_workspace(splash);
        });
    }
    let _ = window.set_title(if english { "RAINY PDF · EN" } else { "RAINY PDF · MN" });
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    let initial_args: Vec<String> = std::env::args().collect();
    let initial_pdfs = extract_pdf_args(&initial_args);

    tauri::Builder::default()
        .manage(StartupFiles(Mutex::new(initial_pdfs)))
        .plugin(tauri_plugin_single_instance::init(|app, argv, _cwd| {
            show_main_window(app);
            for pdf in extract_pdf_args(&argv) {
                let _ = app.emit("open-file", pdf);
            }
        }))
        .plugin(tauri_plugin_dialog::init())
        .setup(|app| {
            if let Some(window) = app.get_webview_window("main") {
                std::thread::spawn(move || {
                    std::thread::sleep(std::time::Duration::from_secs(8));
                    expand_workspace(window);
                });
            }
            let show_item = MenuItem::with_id(app, "show", "RAINY PDF нээх", true, None::<&str>)?;
            let open_item = MenuItem::with_id(app, "open_pdf", "PDF нээх…", true, None::<&str>)?;
            let combine_item =
                MenuItem::with_id(app, "combine_pdfs", "PDF нэгтгэх…", true, None::<&str>)?;
            let images_item =
                MenuItem::with_id(app, "images_to_pdf", "Зураг → PDF…", true, None::<&str>)?;
            let sep = PredefinedMenuItem::separator(app)?;
            let quit_item = MenuItem::with_id(app, "quit", "RAINY PDF-ээс гарах", true, None::<&str>)?;
            let tray_menu = Menu::with_items(
                app,
                &[
                    &show_item,
                    &sep,
                    &open_item,
                    &combine_item,
                    &images_item,
                    &sep,
                    &quit_item,
                ],
            )?;

            let mut tray_builder = TrayIconBuilder::new()
                .tooltip("RAINY PDF · Дарж нээх")
                .menu(&tray_menu)
                .show_menu_on_left_click(false)
                .on_menu_event(|app, event| match event.id().as_ref() {
                    "show" => show_main_window(app),
                    "open_pdf" => {
                        show_main_window(app);
                        let _ = app.emit("tray-action", "open_pdf");
                    }
                    "combine_pdfs" => {
                        show_main_window(app);
                        let _ = app.emit("tray-action", "combine_pdfs");
                    }
                    "images_to_pdf" => {
                        show_main_window(app);
                        let _ = app.emit("tray-action", "images_to_pdf");
                    }
                    "quit" => {
                        show_main_window(app);
                        cmd_quit_app(app.clone());
                    }
                    _ => {}
                })
                .on_tray_icon_event(|tray, event| {
                    if let TrayIconEvent::Click {
                        button: MouseButton::Left,
                        button_state: MouseButtonState::Up,
                        ..
                    } = event
                    {
                        show_main_window(tray.app_handle());
                    }
                });

            if let Ok(app_icon) =
                tauri::image::Image::from_bytes(include_bytes!("../icons/icon.png"))
            {
                if let Some(window) = app.get_webview_window("main") {
                    let _ = window.set_icon(app_icon.clone());
                }
                tray_builder = tray_builder.icon(app_icon);
            } else if let Some(icon) = app.default_window_icon() {
                tray_builder = tray_builder.icon(icon.clone());
            }
            let _tray = tray_builder.build(app)?;
            Ok(())
        })
        .on_window_event(|window, event| {
            if let WindowEvent::CloseRequested { api, .. } = event {
                api.prevent_close();
                cmd_quit_app(window.app_handle().clone());
            }
        })
        .invoke_handler(tauri::generate_handler![
            cmd_get_startup_files,
            cmd_ui_ready,
            cmd_toggle_fullscreen,
            cmd_update_metadata,
            cmd_edit_state,
            cmd_quit_app,
            cmd_create_temp_output,
            cmd_copy_file,
            cmd_inspect_pdf,
            cmd_render_page,
            cmd_extract_text,
            cmd_search_text,
            cmd_merge_pdfs,
            cmd_split_pdf,
            cmd_save_organized,
            cmd_compress_pdf,
            cmd_stamp_signature,
            cmd_font_families,
            cmd_add_text,
            cmd_add_grid,
            cmd_change_object,
            cmd_add_highlight,
            cmd_add_redact,
            cmd_add_stamp,
            cmd_add_watermark,
            cmd_add_sticky_note,
            cmd_add_freehand_ink,
            cmd_crop_pages,
            cmd_add_header_footer_bates,
            cmd_sanitize_metadata,
            cmd_compare_pdfs,
            cmd_summarize_pdf,
            cmd_create_template_pdf,
            cmd_protect_pdf,
            cmd_unlock_pdf,
            cmd_images_to_pdf,
            cmd_export_images,
            cmd_export_docx,
            cmd_export_markdown,
            cmd_export_html,
            cmd_list_bookmarks,
            cmd_list_form_fields,
            cmd_fill_form_fields,
            cmd_preflight_audit,
            cmd_insert_blank_page,
            cmd_burst_pdf,
            cmd_insert_image_on_page,
            cmd_inspect_page_elements,
            cmd_edit_text_block,
            cmd_find_replace_text,
            cmd_replace_pdf_image,
            cmd_delete_pdf_image,
            cmd_docx_to_pdf,
            cmd_create_sample_pdf,
        ])
        .build(tauri::generate_context!())
        .expect("error while building RAINY PDF")
        .run(|_app, _event| {
            #[cfg(target_os = "macos")]
            match _event {
                tauri::RunEvent::Reopen { .. } => show_main_window(_app),
                tauri::RunEvent::Opened { urls } => {
                    show_main_window(_app);
                    for url in urls {
                        if let Ok(path) = url.to_file_path() {
                            let file = path.to_string_lossy().into_owned();
                            if file.to_lowercase().ends_with(".pdf") {
                                let _ = _app.emit("open-file", file);
                            }
                        }
                    }
                }
                _ => {}
            }
        });
}

#[tauri::command]
async fn cmd_add_grid(input:String,page:u32,rect:NormalizedRect,cols:usize,cells:Vec<String>,size:f32,font:String,output:String)->Result<(),String>{
    tauri::async_runtime::spawn_blocking(move || {
        pdf_core::annotate::add_grid(&PathBuf::from(input),page,rect,cols,cells,size,&font,&PathBuf::from(output))
    }).await.map_err(|e|e.to_string())?.map_err(|e|e.to_string())
}

#[tauri::command]
async fn cmd_change_object(input:String,page:u32,index:usize,dest:Option<NormalizedRect>,output:String)->Result<(),String> {
    tauri::async_runtime::spawn_blocking(move || {
        pdf_core::edit_in_place::change_object(&PathBuf::from(input),page,index,dest,&PathBuf::from(output))
    }).await.map_err(|e|e.to_string())?.map_err(|e|e.to_string())
}
