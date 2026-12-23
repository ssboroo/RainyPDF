use crate::components::all_tools_view::AllToolsView;
use crate::components::document_studio::DocumentStudio;
use crate::components::home_view::HomeView;
use crate::components::pdf_spaces_view::PdfSpacesView;
use crate::i18n::Lang;
use crate::icons::*;
use crate::tauri_api::{
    self, format_bytes, listen_tauri_event, now_hhmm, set_document_theme, storage_get,
    storage_remove, storage_set,
};
use crate::types::{OpenTab, RecentFileEntry, SavedSessionTab, StatusKind, StatusMsg};
use leptos::prelude::*;
use wasm_bindgen::JsCast;
use wasm_bindgen::prelude::*;

const RECENT_STORAGE_KEY: &str = "rainypdf.recent.v1";
const THEME_STORAGE_KEY: &str = "rainypdf.theme.v1";
const LANG_STORAGE_KEY: &str = "rainypdf.lang.v1";
const SESSION_STORAGE_KEY: &str = "rainypdf.session.v1";

fn load_recents() -> Vec<RecentFileEntry> {
    storage_get(RECENT_STORAGE_KEY)
        .and_then(|raw| serde_json::from_str(&raw).ok())
        .unwrap_or_default()
}

fn load_theme() -> String {
    match storage_get(THEME_STORAGE_KEY).as_deref() {
        Some("dark") => "dark".to_string(),
        _ => "light".to_string(),
    }
}

fn load_lang() -> Lang {
    storage_get(LANG_STORAGE_KEY)
        .map(|c| Lang::from_code(&c))
        .unwrap_or(Lang::Mn)
}

fn load_saved_session() -> Vec<SavedSessionTab> {
    storage_get(SESSION_STORAGE_KEY)
        .and_then(|raw| serde_json::from_str(&raw).ok())
        .unwrap_or_default()
}

fn save_session_tabs(tabs: &[OpenTab]) {
    if tabs.is_empty() {
        storage_remove(SESSION_STORAGE_KEY);
        return;
    }
    let snapshot: Vec<SavedSessionTab> = tabs
        .iter()
        .map(|t| SavedSessionTab {
            original_path: t.original_path.clone(),
            working_path: t.meta.file_path.clone(),
            file_name: t.meta.file_name.clone(),
            dirty: t.dirty,
        })
        .collect();
    if let Ok(json) = serde_json::to_string(&snapshot) {
        storage_set(SESSION_STORAGE_KEY, &json);
    }
}

struct PaletteItem {
    id: &'static str,
    title: &'static str,
    subtitle: &'static str,
    badge: &'static str,
}

const PALETTE_ITEMS: &[PaletteItem] = &[
    PaletteItem {
        id: "open",
        title: "Open PDF File...",
        subtitle: "Browse local disk (Ctrl+O)",
        badge: "File",
    },
    PaletteItem {
        id: "sample",
        title: "New Sample PDF",
        subtitle: "Generate a clean multi-page test document",
        badge: "Create",
    },
    PaletteItem {
        id: "all_tools",
        title: "All Tools Directory (34 Tools)",
        subtitle: "Browse all 34 PDF tools",
        badge: "View",
    },
    PaletteItem {
        id: "spaces",
        title: "PDF Spaces (Work Across Files)",
        subtitle: "Group PDFs and search across all of them",
        badge: "View",
    },
    PaletteItem {
        id: "home",
        title: "Go to Home Dashboard",
        subtitle: "Recent files, templates & quick actions",
        badge: "View",
    },
    PaletteItem {
        id: "edit",
        title: "Edit PDF (In-Place Text & Images)",
        subtitle: "Click existing text or images directly in stream",
        badge: "Edit",
    },
    PaletteItem {
        id: "export",
        title: "Export PDF (Word .docx / MD / HTML / PNG)",
        subtitle: "Convert to Word, Markdown, HTML, or images",
        badge: "Convert",
    },
    PaletteItem {
        id: "organize",
        title: "Organize Pages Grid",
        subtitle: "Reorder, rotate, duplicate, extract & insert blank",
        badge: "Pages",
    },
    PaletteItem {
        id: "combine",
        title: "Combine / Merge PDFs",
        subtitle: "Merge multiple PDFs into one file",
        badge: "Pages",
    },
    PaletteItem {
        id: "compress",
        title: "Compress PDF",
        subtitle: "Downsample images & compact streams",
        badge: "Optimize",
    },
    PaletteItem {
        id: "sign",
        title: "Fill & Sign (Draw / Type)",
        subtitle: "Transparent /SMask signature stamp",
        badge: "Sign",
    },
    PaletteItem {
        id: "preflight",
        title: "Print & Archival Preflight Audit",
        subtitle: "0–100 score: fonts, images, metadata & encryption",
        badge: "Inspect",
    },
    PaletteItem {
        id: "compare",
        title: "Visual Compare (Pixel + Text Diff)",
        subtitle: "Side-by-side magenta visual diff",
        badge: "Inspect",
    },
    PaletteItem {
        id: "bates",
        title: "Headers, Footers & Bates Numbering",
        subtitle: "Legal exhibit prefixes & page numbering",
        badge: "Pages",
    },
    PaletteItem {
        id: "protect",
        title: "Protect PDF (AES-256 Encryption)",
        subtitle: "Lock PDF with PDF 2.0 AES-256 password",
        badge: "Secure",
    },
    PaletteItem {
        id: "redact",
        title: "Redact Permanently",
        subtitle: "Black out sensitive regions",
        badge: "Secure",
    },
    PaletteItem {
        id: "sanitize",
        title: "Sanitize Hidden Metadata",
        subtitle: "Strip /Info dictionary and XMP metadata",
        badge: "Secure",
    },
    PaletteItem {
        id: "theme",
        title: "Toggle Dark / Light Theme",
        subtitle: "Switch between Dark Studio & Light Paper",
        badge: "UI",
    },
    PaletteItem {
        id: "shortcuts",
        title: "Keyboard Shortcuts Cheat Sheet",
        subtitle: "View all keyboard shortcuts (?)",
        badge: "Help",
    },
];

#[component]
pub fn App() -> impl IntoView {
    let (tabs, set_tabs) = signal::<Vec<OpenTab>>(Vec::new());
    let (active_tab_id, set_active_tab_id) = signal::<String>("home".to_string());
    let (recent_files, set_recent_files) = signal::<Vec<RecentFileEntry>>(load_recents());
    let (theme, set_theme) = signal::<String>(load_theme());
    let (lang, set_lang) = signal::<Lang>(load_lang());
    let (menu_open, set_menu_open) = signal(false);
    let (shortcuts_open, set_shortcuts_open) = signal(false);
    let (palette_open, set_palette_open) = signal(false);
    let (palette_query, set_palette_query) = signal(String::new());
    let (drag_hover, set_drag_hover) = signal(false);
    let (recoverable_session, set_recoverable_session) =
        signal::<Vec<SavedSessionTab>>(load_saved_session());
    let (status, set_status) = signal(StatusMsg {
        kind: StatusKind::Idle,
        text: "Ready".to_string(),
    });

    let set_status_msg = Callback::new(move |(kind, text): (StatusKind, String)| {
        set_status.set(StatusMsg { kind, text });
    });

    // Apply theme to <html data-theme="...">
    Effect::new(move |_| {
        let t = theme.get();
        set_document_theme(&t);
        storage_set(THEME_STORAGE_KEY, &t);
    });

    // Persist language
    Effect::new(move |_| {
        storage_set(LANG_STORAGE_KEY, lang.get().code());
    });

    // Persist recents
    Effect::new(move |_| {
        let list = recent_files.get();
        let trimmed: Vec<_> = list.into_iter().take(30).collect();
        if let Ok(json) = serde_json::to_string(&trimmed) {
            storage_set(RECENT_STORAGE_KEY, &json);
        }
    });

    // Autosave active session snapshot for crash recovery
    Effect::new(move |_| {
        let current = tabs.get();
        if !current.is_empty() {
            save_session_tabs(&current);
        }
    });

    // Open a PDF path in a new or existing tab
    let open_path_with_tool = move |path: String, initial_tool: Option<String>| {
        let existing_id = tabs.with_untracked(|list| {
            list.iter()
                .find(|t| t.original_path == path || t.meta.file_path == path)
                .map(|t| t.id.clone())
        });
        if let Some(id) = existing_id {
            if let Some(tool) = initial_tool {
                set_tabs.update(|list| {
                    if let Some(t) = list.iter_mut().find(|t| t.id == id) {
                        t.initial_tool = Some(tool);
                    }
                });
            }
            set_active_tab_id.set(id);
            return;
        }
        let is_docx = path.to_lowercase().ends_with(".docx");
        set_status.set(StatusMsg {
            kind: StatusKind::Idle,
            text: if is_docx {
                "Converting Word document…".to_string()
            } else {
                "Opening PDF…".to_string()
            },
        });
        wasm_bindgen_futures::spawn_local(async move {
            let effective_path = if is_docx {
                match tauri_api::create_temp_output("word_doc").await {
                    Ok(tmp_pdf) => match tauri_api::docx_to_pdf(&path, &tmp_pdf).await {
                        Ok(_) => tmp_pdf,
                        Err(err) => {
                            set_status.set(StatusMsg {
                                kind: StatusKind::Err,
                                text: format!("Could not open Word document: {err}"),
                            });
                            return;
                        }
                    },
                    Err(err) => {
                        set_status.set(StatusMsg {
                            kind: StatusKind::Err,
                            text: err,
                        });
                        return;
                    }
                }
            } else {
                path.clone()
            };

            match tauri_api::inspect_pdf(&effective_path).await {
                Ok(mut meta) => {
                    if is_docx {
                        let nice_name = std::path::Path::new(&path)
                            .file_name()
                            .map(|s| s.to_string_lossy().to_string())
                            .unwrap_or_else(|| meta.file_name.clone());
                        meta.file_name = nice_name;
                    }
                    let tab_id = format!(
                        "tab-{}-{}",
                        js_sys::Date::now() as u64,
                        (js_sys::Math::random() * 10000.0) as u32
                    );
                    let entry = RecentFileEntry {
                        path: path.clone(),
                        name: meta.file_name.clone(),
                        pages: meta.page_count,
                        size_bytes: meta.file_size_bytes,
                        opened_at: now_hhmm(),
                        starred: recent_files
                            .with_untracked(|r| r.iter().any(|x| x.path == path && x.starred)),
                    };
                    let msg = format!(
                        "Opened {} ({} pages · {})",
                        meta.file_name,
                        meta.page_count,
                        format_bytes(meta.file_size_bytes)
                    );
                    let new_tab = OpenTab {
                        id: tab_id.clone(),
                        saved_snapshot:meta.file_path.clone(),
                        history:vec![if lang.get_untracked()==Lang::Mn {"Эх баримт".into()}else{"Original document".into()}],
                        original_path: if is_docx {
                            effective_path
                        } else {
                            path.clone()
                        },
                        meta,
                        undo_stack: Vec::new(),
                        redo_stack: Vec::new(),
                        dirty: false,
                        initial_tool,
                    };
                    set_tabs.update(|list| list.push(new_tab));
                    set_active_tab_id.set(tab_id);
                    set_recent_files.update(|list| {
                        list.retain(|x| x.path != path);
                        list.insert(0, entry);
                    });
                    set_recoverable_session.set(Vec::new());
                    set_status.set(StatusMsg {
                        kind: StatusKind::Ok,
                        text: msg,
                    });
                }
                Err(err) => {
                    set_status.set(StatusMsg {
                        kind: StatusKind::Err,
                        text: err,
                    });
                }
            }
        });
    };

    let open_path_cb = Callback::new(move |path: String| {
        open_path_with_tool(path, None);
    });

    let open_file_dialog = Callback::new(move |_: ()| {
        wasm_bindgen_futures::spawn_local(async move {
            if let Some(p) = tauri_api::pick_open_pdf().await {
                open_path_with_tool(p, None);
            }
        });
    });

    let create_sample_cb = Callback::new(move |_: ()| {
        wasm_bindgen_futures::spawn_local(async move {
            match tauri_api::create_sample_pdf().await {
                Ok(path) => open_path_with_tool(path, None),
                Err(err) => set_status.set(StatusMsg {
                    kind: StatusKind::Err,
                    text: err,
                }),
            }
        });
    });

    let create_template_cb = Callback::new(move |kind: String| {
        wasm_bindgen_futures::spawn_local(async move {
            match tauri_api::create_template_pdf(&kind).await {
                Ok(path) => open_path_with_tool(path, None),
                Err(err) => set_status.set(StatusMsg {
                    kind: StatusKind::Err,
                    text: err,
                }),
            }
        });
    });

    let combine_files_cb = Callback::new(move |_: ()| {
        wasm_bindgen_futures::spawn_local(async move {
            let files = tauri_api::pick_multiple_pdfs().await;
            if files.len() < 2 {
                return;
            }
            if let Some(out) = tauri_api::pick_save_pdf("combined.pdf").await {
                match tauri_api::merge_pdfs(&files, &out).await {
                    Ok(pages) => {
                        set_status.set(StatusMsg {
                            kind: StatusKind::Ok,
                            text: format!("Combined {} files ({pages} pages)", files.len()),
                        });
                        open_path_with_tool(out, None);
                    }
                    Err(err) => set_status.set(StatusMsg {
                        kind: StatusKind::Err,
                        text: err,
                    }),
                }
            }
        });
    });

    let images_to_pdf_cb = Callback::new(move |_: ()| {
        wasm_bindgen_futures::spawn_local(async move {
            let imgs = tauri_api::pick_images().await;
            if imgs.is_empty() {
                return;
            }
            if let Some(out) = tauri_api::pick_save_pdf("images.pdf").await {
                match tauri_api::images_to_pdf(&imgs, &out).await {
                    Ok(pages) => {
                        set_status.set(StatusMsg {
                            kind: StatusKind::Ok,
                            text: format!("Created {pages}-page PDF from images"),
                        });
                        open_path_with_tool(out, None);
                    }
                    Err(err) => set_status.set(StatusMsg {
                        kind: StatusKind::Err,
                        text: err,
                    }),
                }
            }
        });
    });

    let quick_action_cb = Callback::new(move |tool: String| {
        wasm_bindgen_futures::spawn_local(async move {
            if let Some(path) = tauri_api::pick_open_pdf().await {
                open_path_with_tool(path, Some(tool));
            }
        });
    });

    let toggle_star_cb = Callback::new(move |path: String| {
        set_recent_files.update(|list| {
            if let Some(item) = list.iter_mut().find(|r| r.path == path) {
                item.starred = !item.starred;
            }
        });
    });

    // Apply live edit -> push current file onto undo stack
    let apply_edit_cb = Callback::new(move |(cur_id, new_path, label): (String, String, String)| {
        wasm_bindgen_futures::spawn_local(async move {
            match tauri_api::inspect_pdf(&new_path).await {
                Ok(mut new_meta) => {
                    let Some((previous,original))=tabs.with_untracked(|list| list.iter().find(|t|t.id==cur_id)
                        .map(|t|(t.meta.file_path.clone(),t.original_path.clone()))) else {return};
                    let mut snapshot=previous.clone();
                    if previous==original {
                        let backup=async {
                            let copy=tauri_api::create_temp_output("original").await?;
                            tauri_api::copy_file(&previous,&copy).await?;
                            Ok::<String,String>(copy)
                        }.await;
                        match backup {
                            Ok(path)=>snapshot=path,
                            Err(err)=>{set_status.set(StatusMsg{kind:StatusKind::Err,text:err});return;}
                        }
                    }
                    set_tabs.update(|list| {
                        if let Some(tab) = list.iter_mut().find(|t| t.id == cur_id) {
                            if tab.meta.file_path!=previous {return;}
                            if !tab.dirty {tab.saved_snapshot=snapshot.clone();}
                            new_meta.file_name=tab.meta.file_name.clone();
                            tab.history.truncate(tab.undo_stack.len()+1);
                            tab.history.push(label.clone());
                            tab.undo_stack.push(snapshot);
                            tab.redo_stack.clear();
                            tab.meta = new_meta;
                            tab.dirty = true;
                        }
                    });
                    set_status.set(StatusMsg {
                        kind: StatusKind::Ok,
                        text: format!("{label} — Ctrl+Z to Undo · Ctrl+S to Save"),
                    });
                }
                Err(err) => set_status.set(StatusMsg {
                    kind: StatusKind::Err,
                    text: err,
                }),
            }
        });
    });

    let (history_open,set_history_open)=signal(false);
    let history_request=StoredValue::new(0u64);
    let jump=Callback::new(move |step:usize|{
        let id=active_tab_id.get_untracked();
        let Some(t)=tabs.with_untracked(|all|all.iter().find(|t|t.id==id).cloned()) else{return};
        let mut paths=t.undo_stack.clone();
        paths.push(t.meta.file_path.clone());
        paths.extend(t.redo_stack.iter().rev().cloned());
        let Some(path)=paths.get(step).cloned() else{return};
        let ticket=history_request.get_value().wrapping_add(1);
        history_request.set_value(ticket);
        wasm_bindgen_futures::spawn_local(async move{
            let result=tauri_api::inspect_pdf(&path).await;
            if ticket!=history_request.get_value(){return;}
            match result {
                Ok(mut meta)=>set_tabs.update(|all|{
                    if let Some(tab)=all.iter_mut().find(|v|v.id==id && v.meta.file_path==t.meta.file_path){
                        tab.undo_stack=paths[..step].to_vec();
                        tab.redo_stack=paths[step+1..].iter().rev().cloned().collect();
                        meta.file_name=tab.meta.file_name.clone();
                        tab.dirty=path!=tab.saved_snapshot;
                        tab.meta=meta;
                        set_status.set(StatusMsg{kind:StatusKind::Ok,text:tab.history[step].clone()});
                    }
                }),
                Err(err)=>set_status.set(StatusMsg{kind:StatusKind::Err,text:err})
            }
        });
    });
    let cursor=move ||tabs.with_untracked(|all|all.iter().find(|t|t.id==active_tab_id.get_untracked()).map_or(0,|t|t.undo_stack.len()));
    let undo_cb=Callback::new(move |_:()|{if let Some(i)=cursor().checked_sub(1){jump.run(i);}});
    let redo_cb=Callback::new(move |_:()|jump.run(cursor()+1));

    let save_cb = Callback::new(move |_: ()| {
        let cur_id = active_tab_id.get_untracked();
        let pair = tabs.with_untracked(|list| {
            list.iter().find(|t| t.id == cur_id).map(|t| {
                (
                    t.meta.file_path.clone(),
                    t.original_path.clone(),
                    t.meta.file_name.clone(),
                )
            })
        });
        let Some((working, orig, name)) = pair else {
            return;
        };
        wasm_bindgen_futures::spawn_local(async move {
            match tauri_api::copy_file(&working, &orig).await {
                Ok(()) => {
                    set_tabs.update(|list| {
                        if let Some(t) = list.iter_mut().find(|t| t.id == cur_id) {
                            t.saved_snapshot=working.clone(); t.dirty=t.meta.file_path!=working;
                        }
                    });
                    set_status.set(StatusMsg {
                        kind: StatusKind::Ok,
                        text: format!("Saved {name}"),
                    });
                }
                Err(err) => set_status.set(StatusMsg {
                    kind: StatusKind::Err,
                    text: err,
                }),
            }
        });
    });

    let save_as_cb = Callback::new(move |_: ()| {
        let cur_id = active_tab_id.get_untracked();
        let pair = tabs.with_untracked(|list| {
            list.iter()
                .find(|t| t.id == cur_id)
                .map(|t| (t.meta.file_path.clone(), t.meta.file_name.clone()))
        });
        let Some((working, name)) = pair else {
            return;
        };
        wasm_bindgen_futures::spawn_local(async move {
            if let Some(dest) = tauri_api::pick_save_pdf(&name).await {
                match tauri_api::copy_file(&working, &dest).await {
                    Ok(()) => {
                        set_tabs.update(|list| {
                            if let Some(t) = list.iter_mut().find(|t| t.id == cur_id) {
                                t.original_path = dest.clone();
                                t.saved_snapshot=working.clone(); t.dirty=t.meta.file_path!=working;
                            }
                        });
                        set_status.set(StatusMsg {
                            kind: StatusKind::Ok,
                            text: format!("Saved copy to {dest}"),
                        });
                    }
                    Err(err) => set_status.set(StatusMsg {
                        kind: StatusKind::Err,
                        text: err,
                    }),
                }
            }
        });
    });

    let (closing, set_closing) = signal(None::<String>);
    Effect::new(move |_| {
        let dirty = tabs.with(|list| list.iter().any(|t| t.dirty));
        let english = lang.get() == Lang::En;
        wasm_bindgen_futures::spawn_local(async move {
            let _ = tauri_api::tauri_invoke_unit("cmd_edit_state",
                &serde_json::json!({"dirty":dirty,"english":english})).await;
        });
    });
    let request_quit = move || {
        wasm_bindgen_futures::spawn_local(async { let _ = tauri_api::quit_app().await; });
    };
    let remove_tab = move |id: String| {
        set_closing.set(None);
        let mut list = tabs.get_untracked();
        let Some(index) = list.iter().position(|t|t.id == id) else { return };
        list.remove(index);
        let next = list.get(index).or_else(||list.last()).map(|t|t.id.clone()).unwrap_or_else(||"home".into());
        if list.is_empty() { storage_remove(SESSION_STORAGE_KEY); }
        batch(move || {
            set_tabs.set(list);
            if active_tab_id.get_untracked()==id { set_active_tab_id.set(next); }
        });
    };
    let close_tab = move |id: String| {
        let dirty = tabs.with_untracked(|list| list.iter().any(|t| t.id == id && t.dirty));
        let draft = active_tab_id.get_untracked()==id && web_sys::window().and_then(|w|w.document())
            .and_then(|d| d.query_selector("[data-pending-edit=true]").ok().flatten()).is_some();
        if dirty || draft { set_closing.set(Some(id)); } else { remove_tab(id); }
    };

    // Startup files + Tauri events (file association, System Tray, OS drag-and-drop)
    Effect::new(move |_| {
        wasm_bindgen_futures::spawn_local(async move {
            if let Ok(files) = tauri_api::get_startup_files().await {
                for f in files {
                    open_path_with_tool(f, None);
                }
            }
        });

        listen_tauri_event("open-file", move |payload| {
            if let Some(path) = payload.as_str() {
                open_path_with_tool(path.to_string(), None);
            }
        });

        listen_tauri_event("tray-action", move |payload| match payload.as_str() {
            Some("quit") => request_quit(),
            Some("open_pdf") => open_file_dialog.run(()),
            Some("combine_pdfs") => combine_files_cb.run(()),
            Some("images_to_pdf") => images_to_pdf_cb.run(()),
            _ => {}
        });

        listen_tauri_event("tauri://drag-enter", move |_| set_drag_hover.set(true));
        listen_tauri_event("tauri://drag-leave", move |_| set_drag_hover.set(false));
        listen_tauri_event("tauri://drag-drop", move |payload| {
            set_drag_hover.set(false);
            if let Some(arr) = payload.get("paths").and_then(|v| v.as_array()) {
                let paths: Vec<String> = arr
                    .iter()
                    .filter_map(|v| v.as_str().map(ToString::to_string))
                    .collect();
                let docs: Vec<String> = paths
                    .iter()
                    .filter(|p| {
                        let lo = p.to_lowercase();
                        lo.ends_with(".pdf") || lo.ends_with(".docx")
                    })
                    .cloned()
                    .collect();
                let imgs: Vec<String> = paths
                    .iter()
                    .filter(|p| {
                        let lo = p.to_lowercase();
                        lo.ends_with(".png")
                            || lo.ends_with(".jpg")
                            || lo.ends_with(".jpeg")
                            || lo.ends_with(".webp")
                    })
                    .cloned()
                    .collect();
                for p in docs {
                    open_path_with_tool(p, None);
                }
                if !imgs.is_empty() {
                    wasm_bindgen_futures::spawn_local(async move {
                        if let Ok(tmp) = tauri_api::create_temp_output("dropped_images").await
                            && tauri_api::images_to_pdf(&imgs, &tmp).await.is_ok()
                        {
                            open_path_with_tool(tmp, None);
                        }
                    });
                }
            }
        });
    });

    // Global keyboard shortcuts (Ctrl+K Command Palette, Ctrl+O, Ctrl+S, Ctrl+Z, Ctrl+Y, Ctrl+W, ?)
    Effect::new(move |_| {
        if let Some(win) = web_sys::window() {
            let closure = Closure::<dyn FnMut(web_sys::KeyboardEvent)>::new(
                move |e: web_sys::KeyboardEvent| {
                    if web_sys::window().and_then(|w| w.document()).and_then(|d| d.get_element_by_id("rainy-about")).is_some_and(|el| el.has_attribute("open")) {
                        return;
                    }
                    let ctrl = e.ctrl_key() || e.meta_key();
                    let key = e.key();
                    let tag = e
                        .target()
                        .and_then(|t| t.dyn_into::<web_sys::Element>().ok())
                        .map(|el| el.tag_name())
                        .unwrap_or_default();
                    let in_input = tag == "INPUT" || tag == "TEXTAREA" || tag == "SELECT";

                    if closing.get_untracked().is_some() {
                        if key=="Escape" {set_closing.set(None);}
                        e.prevent_default();
                        return;
                    }
                    if ctrl && key.eq_ignore_ascii_case("k") {
                        e.prevent_default();
                        set_palette_open.update(|v| *v = !*v);
                        set_palette_query.set(String::new());
                        return;
                    }
                    if key == "Escape" {
                        if palette_open.get_untracked() {
                            set_palette_open.set(false);
                            return;
                        }
                        if shortcuts_open.get_untracked() {
                            set_shortcuts_open.set(false);
                            return;
                        }
                        if menu_open.get_untracked() {
                            set_menu_open.set(false);
                            return;
                        }
                    }
                    if ctrl && key.eq_ignore_ascii_case("q") {
                        e.prevent_default();
                        request_quit();
                    } else if ctrl && key.eq_ignore_ascii_case("o") {
                        e.prevent_default();
                        open_file_dialog.run(());
                    } else if ctrl && key.eq_ignore_ascii_case("s") {
                        e.prevent_default();
                        if e.shift_key() {
                            save_as_cb.run(());
                        } else {
                            save_cb.run(());
                        }
                    } else if ctrl && !in_input && key.eq_ignore_ascii_case("z") {
                        e.prevent_default();
                        if e.shift_key() {
                            redo_cb.run(());
                        } else {
                            undo_cb.run(());
                        }
                    } else if ctrl && !in_input && key.eq_ignore_ascii_case("y") {
                        e.prevent_default();
                        redo_cb.run(());
                    } else if ctrl && key.eq_ignore_ascii_case("w") {
                        let cur = active_tab_id.get_untracked();
                        if cur != "home" && cur != "spaces" && cur != "all_tools" {
                            e.prevent_default();
                            close_tab(cur);
                        }
                    } else if !in_input && key == "?" {
                        e.prevent_default();
                        set_shortcuts_open.update(|v| *v = !*v);
                    }
                },
            );
            let _ =
                win.add_event_listener_with_callback("keydown", closure.as_ref().unchecked_ref());
            closure.forget();
        }
    });

    let active_tab_signal: Signal<Option<OpenTab>> = Signal::derive(move || {
        let id = active_tab_id.get();
        tabs.get().into_iter().find(|t| t.id == id)
    });

    let active_doc_name: Signal<Option<String>> = Signal::derive(move || {
        active_tab_signal
            .get()
            .or_else(|| tabs.get().last().cloned())
            .map(|t| t.meta.file_name)
    });

    let last_document = StoredValue::new(String::new());
    Effect::new(move |_| {
        let id = active_tab_id.get();
        if tabs.with(|ts| ts.iter().any(|t| t.id == id)) {
            last_document.set_value(id);
        }
    });
    let run_command = move |cmd: &str| {
        set_palette_open.set(false);
        match cmd {
            "open" => open_file_dialog.run(()),
            "sample" => create_sample_cb.run(()),
            "all_tools" => set_active_tab_id.set("all_tools".to_string()),
            "spaces" => set_active_tab_id.set("spaces".to_string()),
            "home" | "create_template" => set_active_tab_id.set("home".to_string()),
            "combine" => combine_files_cb.run(()),
            "images_to_pdf" => images_to_pdf_cb.run(()),
            "theme" => set_theme.update(|t| {
                *t = if t == "dark" {
                    "light".to_string()
                } else {
                    "dark".to_string()
                }
            }),
            "shortcuts" => set_shortcuts_open.set(true),
            tool => {
                if let Some(tab) = tabs.with_untracked(|l| l.iter().find(|t| t.id == last_document.get_value()).or_else(|| l.last()).cloned()) {
                    let id = tab.id.clone();
                    let tool_s = tool.to_string();
                    set_tabs.update(|list| {
                        if let Some(t) = list.iter_mut().find(|x| x.id == id) {
                            t.initial_tool = Some(tool_s);
                        }
                    });
                    set_active_tab_id.set(id);
                } else {
                    quick_action_cb.run(tool.to_string());
                }
            }
        }
    };

    let select_tool_from_dir = Callback::new(move |tool_id: String| {
        run_command(&tool_id);
    });

    view! {
        <div class="app-shell">
            <Show when=move || closing.get().is_some()>
                <div class="close-shade">
                    <section class="close-card" role="alertdialog" aria-modal="true">
                        <strong>{move || if lang.get()==Lang::Mn {"Хадгалалгүй хаах уу?"} else {"Close without saving?"}}</strong>
                        <p>{move || if lang.get()==Lang::Mn {"Хаавал хадгалаагүй өөрчлөлтүүд устах болно."}else{"Unsaved changes will be lost."}}</p>
                        <button class="btn" on:click=move |_|set_closing.set(None)>{move || if lang.get()==Lang::Mn {"Буцах"} else {"Cancel"}}</button>
                        <button class="btn btn-danger" on:click=move |_|if let Some(id)=closing.get_untracked(){remove_tab(id)}>{move || if lang.get()==Lang::Mn {"Хадгалахгүй хаах"}else{"Discard and close"}}</button>
                    </section>
                </div>
            </Show>
            <Show when=move ||history_open.get() && active_tab_signal.with(Option::is_some)>
                <aside class="history-panel">
                    <div class="history-heading">
                        <strong>{move ||if lang.get()==Lang::Mn {"Үйлдлийн түүх"} else {"History"}}</strong>
                        <button class="mini-btn" on:click=move |_|set_history_open.set(false)>{svg_icon(IC_X,16,"currentColor")}</button>
                    </div>
                    <div class="history-list">
                        {move ||active_tab_signal.get().map(|t|{
                            let position=t.undo_stack.len();
                            let mut paths=t.undo_stack;
                            paths.push(t.meta.file_path);
                            paths.extend(t.redo_stack.into_iter().rev());
                            let mn=lang.get()==Lang::Mn;
                            t.history.into_iter().enumerate().map(|(i,name)|{
                                let saved=paths.get(i)==Some(&t.saved_snapshot);
                                view!{
                                    <button class={if i==position {"history-now"}else if i>position {"history-next"}else{""}}
                                        on:click=move |_|jump.run(i)>
                                        <span>{format!("{i:02}")}</span><span>{name}</span>
                                        {saved.then(|| view!{<small>{if mn {"Хадгалсан"}else{"Saved"}}</small>})}
                                    </button>
                                }
                            }).collect_view()
                        })}
                    </div>
                    <div class="history-bottom">
                        <button class="btn" disabled=move ||active_tab_signal.get().is_none_or(|t|t.undo_stack.is_empty()) on:click=move |_|undo_cb.run(())>
                            {move ||if lang.get()==Lang::Mn{"Буцаах"}else{"Undo"}}
                        </button>
                        <button class="btn" disabled=move ||active_tab_signal.get().is_none_or(|t|t.redo_stack.is_empty()) on:click=move |_|redo_cb.run(())>
                            {move ||if lang.get()==Lang::Mn{"Дахин хийх"}else{"Redo"}}
                        </button>
                    </div>
                </aside>
            </Show>
            // Top Chrome Bar (Acrobat-style multi-tab navigation)
            <header class="chrome-bar">
                <div class="chrome-left">
                    <img class="rainy-mark" src="/logo.png" alt="RAINY PDF" />
                    <div style="position:relative">
                        <button
                            type="button"
                            class="chrome-btn"
                            on:click=move |_| set_menu_open.update(|v| *v = !*v)
                        >
                            {svg_icon(IC_MENU, 15, "currentColor")}
                            <span>"Menu"</span>
                        </button>
                        <Show when=move || menu_open.get()>
                            <div class="dropdown-menu">
                                <button type="button" on:click=move |_| { set_menu_open.set(false); open_file_dialog.run(()); }>
                                    "Open PDF… (Ctrl+O)"
                                </button>
                                <button type="button" on:click=move |_| { set_menu_open.set(false); create_sample_cb.run(()); }>
                                    "New Sample PDF"
                                </button>
                                <button type="button" on:click=move |_| { set_menu_open.set(false); combine_files_cb.run(()); }>
                                    "Combine PDFs…"
                                </button>
                                <button type="button" on:click=move |_| { set_menu_open.set(false); set_palette_open.set(true); }>
                                    "Command Palette (Ctrl+K)"
                                </button>
                                <button type="button" on:click=move |_| { set_menu_open.set(false); set_shortcuts_open.set(true); }>
                                    "Keyboard Shortcuts (?)"
                                </button>
                                <button type="button" on:click=move |_| {
                                    set_menu_open.set(false);
                                    if let Some(dialog) = web_sys::window().and_then(|w| w.document()).and_then(|d| d.get_element_by_id("rainy-about"))
                                        .and_then(|el| el.dyn_into::<web_sys::HtmlDialogElement>().ok()) {
                                        let _ = dialog.show_modal();
                                    }
                                }>
                                    "About RAINY PDF"
                                </button>
                                <div class="dropdown-divider" />
                                <button type="button" style="color:var(--danger)" on:click=move |_| {
                                    set_menu_open.set(false);
                                    request_quit();
                                }>
                                    "Quit RAINY PDF"
                                </button>
                            </div>
                        </Show>
                    </div>

                    <button
                        type="button"
                        class=move || if active_tab_id.get() == "home" { "chrome-btn active" } else { "chrome-btn" }
                        title="Home"
                        on:click=move |_| set_active_tab_id.set("home".to_string())
                    >
                        {svg_icon(IC_HOME, 15, "currentColor")}
                    </button>

                    <button
                        type="button"
                        class=move || if active_tab_id.get() == "all_tools" { "chrome-btn active" } else { "chrome-btn" }
                        on:click=move |_| set_active_tab_id.set("all_tools".to_string())
                    >
                        {svg_icon(IC_GRID, 15, "currentColor")}
                        <span>{move || lang.get().all_tools()}</span>
                    </button>

                    <div class="doc-tabs">
                        <For
                            each=move || tabs.get()
                            key=|t| (t.id.clone(),t.dirty)
                            children=move |tab| {
                                let tid = tab.id.clone();
                                let tid_click = tab.id.clone();
                                let tid_close = tab.id.clone();
                                let fname = tab.meta.file_name.clone();
                                let dirty = tab.dirty;
                                view! {
                                    <div
                                        class=move || if active_tab_id.get() == tid { "doc-tab active" } else { "doc-tab" }
                                    >
                                        <button type="button" class="tab-focus" on:click=move |_| set_active_tab_id.set(tid_click.clone())>
                                        {svg_icon(IC_STAR, 12, "#f59e0b")}
                                        <span class="doc-tab-name">{fname}</span>
                                        {dirty.then(|| view! { <span title="Unsaved edits" style="color:#f59e0b;font-weight:700">"●"</span> })}
                                        </button>
                                        <button
                                            type="button"
                                            class="doc-tab-close"
                                            title="Close tab (Ctrl+W)"
                                            on:click=move |ev| {
                                                ev.stop_propagation();
                                                close_tab(tid_close.clone());
                                            }
                                        >
                                            {svg_icon(IC_X, 12, "currentColor")}
                                        </button>
                                    </div>
                                }
                            }
                        />
                    </div>

                    <button
                        type="button"
                        class=move || if active_tab_id.get() == "spaces" { "chrome-btn spaces-pill active" } else { "chrome-btn spaces-pill" }
                        on:click=move |_| set_active_tab_id.set("spaces".to_string())
                    >
                        {svg_icon(IC_LAYERS, 14, "var(--blue)")}
                        <span>{move || lang.get().work_across_files()}</span>
                    </button>

                    <button
                        type="button"
                        class="chrome-btn chrome-btn-outline"
                        on:click=move |_| create_sample_cb.run(())
                    >
                        {svg_icon(IC_PLUS, 14, "currentColor")}
                        <span>"Create"</span>
                    </button>
                </div>

                <div class="chrome-right">
                    <Show when=move ||active_tab_signal.with(Option::is_some)>
                        <button class="chrome-btn" on:click=move |_|set_history_open.update(|v|*v=!*v)>
                            {svg_icon(IC_CLOCK,16,"currentColor")}
                            {move ||if lang.get()==Lang::Mn {"Түүх"}else{"History"}}
                        </button>
                    </Show>
                    <button
                        type="button"
                        class="chrome-btn chrome-btn-outline"
                        title="Command Palette (Ctrl+K)"
                        on:click=move |_| {
                            set_palette_query.set(String::new());
                            set_palette_open.set(true);
                        }
                    >
                        {svg_icon(IC_SEARCH, 13, "currentColor")}
                        <span style="font-size:11.5px;opacity:0.85">"Search"</span>
                        <kbd>"Ctrl+K"</kbd>
                    </button>

                    <select
                        aria-label="Language"
                        title=move || if tabs.get().is_empty() { lang.get().label() } else { "Close documents to change language" }
                        class="lang-select"
                        disabled=move || !tabs.get().is_empty()
                        on:change=move |ev| {
                            let val = event_target_value(&ev);
                            storage_set(LANG_STORAGE_KEY, &val);
                            set_lang.set(Lang::from_code(&val));
                            if let Some(win) = web_sys::window() { let _ = win.location().reload(); }
                        }
                    >
                        {Lang::ALL.iter().map(|l| {
                            let code = l.code();
                            let upper = code.to_ascii_uppercase();
                            let lbl = l.label();
                            view! {
                                <option value=code title=lbl selected=move || lang.get().code() == code>
                                    {upper}
                                </option>
                            }
                        }).collect_view()}
                    </select>

                    <button
                        type="button"
                        class="rail-btn"
                        title="Keyboard Shortcuts (?)"
                        on:click=move |_| set_shortcuts_open.set(true)
                    >
                        {svg_icon(IC_KEYBOARD, 15, "currentColor")}
                    </button>

                    <button
                        type="button"
                        class="rail-btn"
                        title="Toggle Dark / Light theme"
                        on:click=move |_| set_theme.update(|t| {
                            *t = if t == "dark" { "light".to_string() } else { "dark".to_string() };
                        })
                    >
                        {move || if theme.get() == "dark" {
                            svg_icon(IC_SUN, 15, "currentColor")
                        } else {
                            svg_icon(IC_MOON, 15, "currentColor")
                        }}
                    </button>
                </div>
            </header>

            // Crash Recovery Banner (if a prior unsaved session exists)
            <Show when=move || !recoverable_session.get().is_empty() && tabs.get().is_empty()>
                <div style="display:flex;align-items:center;justify-content:space-between;padding:8px 16px;background:rgba(59,130,246,0.14);border-bottom:1px solid rgba(59,130,246,0.35);font-size:13px">
                    <span>
                        "Recovered previous session ("
                        {move || recoverable_session.get().len()}
                        " document tab(s)). Would you like to restore?"
                    </span>
                    <div style="display:flex;gap:8px">
                        <button
                            type="button"
                            class="btn btn-primary"
                            on:click=move |_| {
                                let saved = recoverable_session.get_untracked();
                                set_recoverable_session.set(Vec::new());
                                for item in saved {
                                    open_path_with_tool(item.working_path, None);
                                }
                            }
                        >
                            "Restore Session"
                        </button>
                        <button
                            type="button"
                            class="btn"
                            on:click=move |_| {
                                set_recoverable_session.set(Vec::new());
                                storage_remove(SESSION_STORAGE_KEY);
                            }
                        >
                            "Dismiss"
                        </button>
                    </div>
                </div>
            </Show>

            // Main Active View (direct flex child matching styles.css)
            <div style="flex:1;min-height:0;display:flex;flex-direction:column;overflow:hidden">
                {move || {
                    let view_id = active_tab_id.get();
                    if view_id == "home" {
                        view! {
                            <HomeView
                                lang=lang
                                recent_files=recent_files
                                on_open_file=open_file_dialog
                                on_open_path=open_path_cb
                                on_open_spaces=Callback::new(move |_| set_active_tab_id.set("spaces".to_string()))
                                on_open_all_tools=Callback::new(move |_| set_active_tab_id.set("all_tools".to_string()))
                                on_toggle_star=toggle_star_cb
                                on_combine_files=combine_files_cb
                                on_images_to_pdf=images_to_pdf_cb
                                on_create_sample=create_sample_cb
                                on_create_template=create_template_cb
                                on_quick_action=quick_action_cb
                            />
                        }.into_any()
                    } else if view_id == "all_tools" {
                        view! {
                            <AllToolsView
                                lang=lang
                                active_doc_name=active_doc_name
                                on_select_tool=select_tool_from_dir
                                on_back=Callback::new(move |_| set_active_tab_id.set("home".to_string()))
                            />
                        }.into_any()
                    } else if view_id == "spaces" {
                        view! {
                            <PdfSpacesView
                                on_open_pdf=open_path_cb
                                on_status=set_status_msg
                            />
                        }.into_any()
                    } else if let Some(current_tab) = active_tab_signal.get_untracked() {
                        let editing_id = StoredValue::new(current_tab.id.clone());
                        let tab_sig = Signal::derive(move || {
                            active_tab_signal.get().unwrap_or_else(|| current_tab.clone())
                        });
                        view! {
                            <DocumentStudio
                                tab=tab_sig
                                on_apply_edit=Callback::new(move |(path,label): (String,String)| {
                                    if let Some(id) = editing_id.try_get_value() {
                                        apply_edit_cb.run((id,path,label));
                                    }
                                })
                                on_consume_tool=Callback::new(move |id: String| {
                                    set_tabs.update(|list| {
                                        if let Some(tab) = list.iter_mut().find(|t| t.id == id) {
                                            tab.initial_tool = None;
                                        }
                                    });
                                })
                                on_undo=undo_cb
                                on_redo=redo_cb
                                on_save=save_cb
                                on_save_as=save_as_cb
                                on_open_path=open_path_cb
                                on_status=set_status_msg
                            />
                        }.into_any()
                    } else {
                        view! {
                            <HomeView
                                lang=lang
                                recent_files=recent_files
                                on_open_file=open_file_dialog
                                on_open_path=open_path_cb
                                on_open_spaces=Callback::new(move |_| set_active_tab_id.set("spaces".to_string()))
                                on_open_all_tools=Callback::new(move |_| set_active_tab_id.set("all_tools".to_string()))
                                on_toggle_star=toggle_star_cb
                                on_combine_files=combine_files_cb
                                on_images_to_pdf=images_to_pdf_cb
                                on_create_sample=create_sample_cb
                                on_create_template=create_template_cb
                                on_quick_action=quick_action_cb
                            />
                        }.into_any()
                    }
                }}
            </div>

            // Bottom Status Bar
            <footer class="status-bar">
                <span class=move || match status.get().kind {
                    StatusKind::Ok => "status-ok",
                    StatusKind::Err => "status-err",
                    StatusKind::Idle => "",
                }>
                    {move || status.get().text}
                </span>
                <span>
                    "RAINY PDF 1.2.2 · "
                    <kbd>"Ctrl+K"</kbd>" Command Palette · "
                    <kbd>"?"</kbd>" Shortcuts"
                </span>
            </footer>

            // Native OS Drag-and-Drop Overlay
            <Show when=move || drag_hover.get()>
                <div class="dropzone-overlay">
                    <div class="dropzone-card">
                        {svg_icon(IC_UPLOAD, 42, "#e5484d")}
                        <h3>"Drop PDFs, Word (.docx), or Images Anywhere"</h3>
                        <p>"PDF and Word documents open in a new tab · PNG, JPEG, and WebP convert to PDF"</p>
                    </div>
                </div>
            </Show>

            // Ctrl+K Command Palette Modal
            <Show when=move || palette_open.get()>
                <div class="modal-backdrop" on:click=move |_| set_palette_open.set(false)>
                    <div class="modal" style="max-width:580px;width:92%" on:click=move |e| e.stop_propagation()>
                        <div style="display:flex;align-items:center;gap:10px;padding-bottom:12px;border-bottom:1px solid var(--border)">
                            {svg_icon(IC_SEARCH, 16, "#94a3b8")}
                            <input
                                type="text"
                                autofocus=true
                                placeholder=move || lang.get().command_palette_placeholder()
                                prop:value=move || palette_query.get()
                                on:input=move |ev| set_palette_query.set(event_target_value(&ev))
                                style="flex:1;background:transparent;border:none;outline:none;color:var(--text);font-size:15px"
                            />
                            <kbd>"Esc"</kbd>
                        </div>
                        <div style="max-height:360px;overflow-y:auto;margin-top:8px;display:flex;flex-direction:column;gap:4px">
                            {move || {
                                let q = palette_query.get().to_lowercase();
                                PALETTE_ITEMS
                                    .iter()
                                    .filter(|item| {
                                        q.is_empty()
                                            || item.title.to_lowercase().contains(&q)
                                            || item.subtitle.to_lowercase().contains(&q)
                                            || item.badge.to_lowercase().contains(&q)
                                    })
                                    .map(|item| {
                                        let id = item.id;
                                        view! {
                                            <button
                                                type="button"
                                                class="tool-row"
                                                style="display:flex;justify-content:space-between;align-items:center;padding:10px 12px;border-radius:8px"
                                                on:click=move |_| run_command(id)
                                            >
                                                <div style="text-align:left">
                                                    <div style="font-weight:600;font-size:13px">{item.title}</div>
                                                    <div style="font-size:11px;color:var(--text-muted)">{item.subtitle}</div>
                                                </div>
                                                <span style="font-size:11px;padding:2px 8px;border-radius:999px;background:var(--bg-card);border:1px solid var(--border);color:var(--text-muted)">
                                                    {item.badge}
                                                </span>
                                            </button>
                                        }
                                    })
                                    .collect_view()
                            }}
                        </div>
                    </div>
                </div>
            </Show>

            // Keyboard Shortcuts Cheat Sheet Modal
            <Show when=move || shortcuts_open.get()>
                <div class="modal-backdrop" on:click=move |_| set_shortcuts_open.set(false)>
                    <div class="modal" style="max-width:540px;width:92%" on:click=move |e| e.stop_propagation()>
                        <div style="display:flex;justify-content:space-between;align-items:center;margin-bottom:14px">
                            <h3 style="margin:0">"Keyboard Shortcuts"</h3>
                            <button type="button" class="mini-btn" on:click=move |_| set_shortcuts_open.set(false)>
                                {svg_icon(IC_X, 15, "currentColor")}
                            </button>
                        </div>
                        <div style="display:grid;grid-template-columns:1fr 1fr;gap:8px 18px;font-size:13px">
                            <div><kbd>"Ctrl+K"</kbd>" Command Palette"</div>
                            <div><kbd>"Ctrl+O"</kbd>" Open PDF"</div>
                            <div><kbd>"Ctrl+S"</kbd>" / "<kbd>"Ctrl+Shift+S"</kbd>" Save / As"</div>
                            <div><kbd>"Ctrl+Z"</kbd>" / "<kbd>"Ctrl+Y"</kbd>" Undo / Redo"</div>
                            <div><kbd>"Ctrl+F"</kbd>" Find in PDF"</div>
                            <div><kbd>"Ctrl+D"</kbd>" Edit Properties"</div>
                            <div><kbd>"Ctrl+P"</kbd>" Print PDF"</div>
                            <div><kbd>"F11"</kbd>" / "<kbd>"Ctrl+L"</kbd>" Presentation Mode"</div>
                            <div><kbd>"Ctrl+0"</kbd>" / "<kbd>"1"</kbd>" / "<kbd>"2"</kbd>" Fit / 100% / Width"</div>
                            <div><kbd>"Pinch"</kbd>" / "<kbd>"Ctrl+Wheel"</kbd>" Smooth Zoom"</div>
                            <div><kbd>"↑ ↓ ← →"</kbd>" / "<kbd>"\x53pace"</kbd>" Scroll & Slides"</div>
                            <div><kbd>"Ctrl+Shift+±"</kbd>" Rotate CW / CCW"</div>
                            <div><kbd>"V"</kbd>" / "<kbd>"H"</kbd>" / "<kbd>"E"</kbd>" Select / Hand / Edit"</div>
                            <div><kbd>"T"</kbd>" / "<kbd>"U"</kbd>" / "<kbd>"S"</kbd>" / "<kbd>"D"</kbd>" Annotate"</div>
                            <div><kbd>"F4"</kbd>" / "<kbd>"F8"</kbd>" Toggle Sidebars"</div>
                            <div><kbd>"Ctrl+W"</kbd>" / "<kbd>"?"</kbd>" Close Tab / Help"</div>
                        </div>
                    </div>
                </div>
            </Show>
        </div>
    }
}
