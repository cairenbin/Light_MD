mod watcher;

use serde::Serialize;
use std::collections::{BTreeSet, HashSet};
use std::fs;
use std::io::{self, Read, Write};
use std::net::IpAddr;
use ureq::unversioned::resolver::{DefaultResolver, ResolvedSocketAddrs, Resolver};
use ureq::unversioned::transport::{DefaultConnector, NextTimeout};
use std::sync::LazyLock;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use base64::Engine;
use tauri::menu::{AboutMetadata, Menu, MenuItem, PredefinedMenuItem, Submenu};
use tauri::{Emitter, Manager, State};
use tauri_plugin_log::{Builder as LogBuilder, RotationStrategy, Target, TargetKind};
use watcher::WatcherState;

const ALLOWED_EXTENSIONS: &[&str] = &["md", "markdown", "txt"];
const ALLOWED_EXPORT_HTML_EXTENSIONS: &[&str] = &["html", "htm"];
const ALLOWED_EXPORT_PDF_EXTENSIONS: &[&str] = &["pdf"];
const ALLOWED_IMAGE_EXTENSIONS: &[&str] = &["png", "jpg", "jpeg", "gif", "webp", "bmp", "svg", "avif"];
const FONT_EXTENSIONS: &[&str] = &["ttf", "otf", "ttc", "otc"];

#[derive(Clone, Copy)]
enum MenuLocale {
    En,
    Zh,
    Ja,
}

struct MenuLabels {
    file_menu: &'static str,
    edit_menu: &'static str,
    formatting_menu: &'static str,
    view_menu: &'static str,
    help_menu: &'static str,
    file_new: &'static str,
    file_open: &'static str,
    file_open_recent: &'static str,
    file_save: &'static str,
    file_save_as: &'static str,
    file_export_html: &'static str,
    file_export_pdf: &'static str,
    file_clean_unused_assets: &'static str,
    file_download_remote_images: &'static str,
    file_close: &'static str,
    edit_undo: &'static str,
    edit_redo: &'static str,
    edit_cut: &'static str,
    edit_copy: &'static str,
    edit_paste: &'static str,
    edit_select_all: &'static str,
    edit_find: &'static str,
    edit_replace: &'static str,
    format_bold: &'static str,
    format_italic: &'static str,
    format_strikethrough: &'static str,
    format_link: &'static str,
    format_code: &'static str,
    format_quote: &'static str,
    view_write: &'static str,
    view_split: &'static str,
    view_read: &'static str,
    view_zoom_in: &'static str,
    view_zoom_out: &'static str,
    view_actual_size: &'static str,
    view_toggle_sidebar: &'static str,
    view_toggle_theme: &'static str,
}

fn parse_menu_locale(value: &str) -> MenuLocale {
    match value {
        "zh" => MenuLocale::Zh,
        "ja" => MenuLocale::Ja,
        _ => MenuLocale::En,
    }
}

fn menu_labels(locale: MenuLocale) -> MenuLabels {
    match locale {
        MenuLocale::En => MenuLabels {
            file_menu: "File",
            edit_menu: "Edit",
            formatting_menu: "Formatting",
            view_menu: "View",
            help_menu: "Help",
            file_new: "New",
            file_open: "Open...",
            file_open_recent: "Open Recent",
            file_save: "Save",
            file_save_as: "Save As...",
            file_export_html: "Export HTML...",
            file_export_pdf: "Export PDF...",
            file_clean_unused_assets: "Clean Unused Assets...",
            file_download_remote_images: "Download Remote Images...",
            file_close: "Close Document",
            edit_undo: "Undo",
            edit_redo: "Redo",
            edit_cut: "Cut",
            edit_copy: "Copy",
            edit_paste: "Paste",
            edit_select_all: "Select All",
            edit_find: "Find",
            edit_replace: "Replace",
            format_bold: "Bold",
            format_italic: "Italic",
            format_strikethrough: "Strikethrough",
            format_link: "Link",
            format_code: "Code",
            format_quote: "Blockquote",
            view_write: "Write Mode",
            view_split: "Split Mode",
            view_read: "Read Mode",
            view_zoom_in: "Zoom In",
            view_zoom_out: "Zoom Out",
            view_actual_size: "Actual Size",
            view_toggle_sidebar: "Toggle Documents Sidebar",
            view_toggle_theme: "Toggle Theme",
        },
        MenuLocale::Zh => MenuLabels {
            file_menu: "文件",
            edit_menu: "编辑",
            formatting_menu: "格式",
            view_menu: "视图",
            help_menu: "帮助",
            file_new: "新建",
            file_open: "打开...",
            file_open_recent: "最近打开",
            file_save: "保存",
            file_save_as: "另存为...",
            file_export_html: "导出 HTML...",
            file_export_pdf: "导出 PDF...",
            file_clean_unused_assets: "清理未使用资源...",
            file_download_remote_images: "下载远程图片...",
            file_close: "关闭文档",
            edit_undo: "撤销",
            edit_redo: "重做",
            edit_cut: "剪切",
            edit_copy: "复制",
            edit_paste: "粘贴",
            edit_select_all: "全选",
            edit_find: "查找",
            edit_replace: "替换",
            format_bold: "加粗",
            format_italic: "斜体",
            format_strikethrough: "删除线",
            format_link: "链接",
            format_code: "代码",
            format_quote: "引用块",
            view_write: "写作模式",
            view_split: "分栏模式",
            view_read: "阅读模式",
            view_zoom_in: "放大",
            view_zoom_out: "缩小",
            view_actual_size: "实际大小",
            view_toggle_sidebar: "切换文档侧栏",
            view_toggle_theme: "切换主题",
        },
        MenuLocale::Ja => MenuLabels {
            file_menu: "ファイル",
            edit_menu: "編集",
            formatting_menu: "書式",
            view_menu: "表示",
            help_menu: "ヘルプ",
            file_new: "新規作成",
            file_open: "開く...",
            file_open_recent: "最近開いたファイル",
            file_save: "保存",
            file_save_as: "名前を付けて保存...",
            file_export_html: "HTMLを書き出す...",
            file_export_pdf: "PDFを書き出す...",
            file_clean_unused_assets: "未使用アセットを整理...",
            file_download_remote_images: "リモート画像をダウンロード...",
            file_close: "ドキュメントを閉じる",
            edit_undo: "元に戻す",
            edit_redo: "やり直し",
            edit_cut: "切り取り",
            edit_copy: "コピー",
            edit_paste: "貼り付け",
            edit_select_all: "すべてを選択",
            edit_find: "検索",
            edit_replace: "置換",
            format_bold: "太字",
            format_italic: "斜体",
            format_strikethrough: "取り消し線",
            format_link: "リンク",
            format_code: "コード",
            format_quote: "引用ブロック",
            view_write: "書き込みモード",
            view_split: "分割モード",
            view_read: "閲覧モード",
            view_zoom_in: "拡大",
            view_zoom_out: "縮小",
            view_actual_size: "実際のサイズ",
            view_toggle_sidebar: "ドキュメントサイドバーを切り替え",
            view_toggle_theme: "テーマを切り替え",
        },
    }
}

fn has_allowed_extension(path: &Path) -> bool {
    path.extension()
        .and_then(|ext| ext.to_str())
        .map(|ext| {
            let lowered = ext.to_ascii_lowercase();
            ALLOWED_EXTENSIONS.iter().any(|allowed| *allowed == lowered)
        })
        .unwrap_or(false)
}

fn has_allowed_image_extension(path: &Path) -> bool {
    path.extension()
        .and_then(|ext| ext.to_str())
        .map(|ext| {
            let lowered = ext.to_ascii_lowercase();
            ALLOWED_IMAGE_EXTENSIONS
                .iter()
                .any(|allowed| *allowed == lowered)
        })
        .unwrap_or(false)
}

fn has_allowed_export_html_extension(path: &Path) -> bool {
    path.extension()
        .and_then(|ext| ext.to_str())
        .map(|ext| {
            let lowered = ext.to_ascii_lowercase();
            ALLOWED_EXPORT_HTML_EXTENSIONS
                .iter()
                .any(|allowed| *allowed == lowered)
        })
        .unwrap_or(false)
}

fn has_allowed_export_pdf_extension(path: &Path) -> bool {
    path.extension()
        .and_then(|ext| ext.to_str())
        .map(|ext| {
            let lowered = ext.to_ascii_lowercase();
            ALLOWED_EXPORT_PDF_EXTENSIONS
                .iter()
                .any(|allowed| *allowed == lowered)
        })
        .unwrap_or(false)
}

fn validate_path_for_read(path: &Path) -> Result<(), String> {
    if !has_allowed_extension(path) {
        return Err("Unsupported file type".to_string());
    }
    let metadata = fs::symlink_metadata(path).map_err(|error| error.to_string())?;
    if metadata.file_type().is_symlink() {
        return Err("Symlinks are not allowed".to_string());
    }
    if !metadata.is_file() {
        return Err("Not a regular file".to_string());
    }
    Ok(())
}

fn validate_path_for_write(path: &Path) -> Result<(), String> {
    if !has_allowed_extension(path) {
        return Err("Unsupported file type".to_string());
    }
    if let Ok(metadata) = fs::symlink_metadata(path) {
        if metadata.file_type().is_symlink() {
            return Err("Symlinks are not allowed".to_string());
        }
        if !metadata.is_file() {
            return Err("Not a regular file".to_string());
        }
    }
    Ok(())
}

fn validate_export_html_path_for_write(path: &Path) -> Result<(), String> {
    if !has_allowed_export_html_extension(path) {
        return Err("Unsupported file type".to_string());
    }
    if let Ok(metadata) = fs::symlink_metadata(path) {
        if metadata.file_type().is_symlink() {
            return Err("Symlinks are not allowed".to_string());
        }
        if !metadata.is_file() {
            return Err("Not a regular file".to_string());
        }
    }
    Ok(())
}

fn validate_export_pdf_path_for_write(path: &Path) -> Result<(), String> {
    if !has_allowed_export_pdf_extension(path) {
        return Err("Unsupported file type".to_string());
    }
    if let Ok(metadata) = fs::symlink_metadata(path) {
        if metadata.file_type().is_symlink() {
            return Err("Symlinks are not allowed".to_string());
        }
        if !metadata.is_file() {
            return Err("Not a regular file".to_string());
        }
    }
    Ok(())
}

fn normalize_export_html_save_path(mut path: PathBuf) -> PathBuf {
    if path.extension().is_none() {
        path.set_extension("html");
    }
    path
}

fn normalize_export_pdf_save_path(mut path: PathBuf) -> PathBuf {
    if path.extension().is_none() {
        path.set_extension("pdf");
    }
    path
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct MarkdownFile {
    path: String,
    name: String,
    content: String,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct SavedMarkdownFile {
    path: String,
    name: String,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct SavedHtmlFile {
    path: String,
    name: String,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct SavedPdfFile {
    path: String,
    name: String,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct SavedImageAsset {
    file_name: String,
    relative_path: String,
    absolute_path: String,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct CleanedAssetsResult {
    moved_count: usize,
    moved_files: Vec<String>,
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_opener::init())
        .plugin(
            LogBuilder::default()
                .targets([
                    Target::new(TargetKind::LogDir {
                        file_name: Some("error".into()),
                    }),
                    Target::new(TargetKind::Stdout),
                ])
                .level(log::LevelFilter::Warn)
                .max_file_size(1_000_000)
                .rotation_strategy(RotationStrategy::KeepOne)
                .build(),
        )
        .setup(|app| {
            let watcher_state = watcher::init(app.handle().clone());
            app.manage(watcher_state);
            Ok(())
        })
        .menu(build_app_menu)
        .on_menu_event(|app, event| {
            let menu_id = event.id().as_ref();

            if matches!(
                menu_id,
                "file.new"
                    | "file.open"
                    | "file.open_recent.1"
                    | "file.open_recent.2"
                    | "file.open_recent.3"
                    | "file.open_recent.4"
                    | "file.open_recent.5"
                    | "file.open_recent.6"
                    | "file.open_recent.7"
                    | "file.open_recent.8"
                    | "file.open_recent.9"
                    | "file.open_recent.10"
                    | "file.save"
                    | "file.save_as"
                    | "file.export_html"
                    | "file.export_pdf"
                    | "file.clean_unused_assets"
                    | "file.download_remote_images"
                    | "file.close"
                    | "edit.undo"
                    | "edit.redo"
                    | "edit.cut"
                    | "edit.copy"
                    | "edit.paste"
                    | "edit.select_all"
                    | "edit.find"
                    | "edit.replace"
                    | "format.bold"
                    | "format.italic"
                    | "format.strikethrough"
                    | "format.link"
                    | "format.code"
                    | "format.quote"
                    | "view.write"
                    | "view.split"
                    | "view.preview"
                    | "view.zoom_in"
                    | "view.zoom_out"
                    | "view.actual_size"
                    | "view.toggle_sidebar"
                    | "view.toggle_theme"
            ) {
                let _ = app.emit("app-menu-action", menu_id.to_string());
            }
        })
        .invoke_handler(tauri::generate_handler![
            open_markdown_file,
            open_markdown_file_from_path,
            copy_image_to_assets,
            save_image_to_assets,
            download_remote_image,
            read_image_as_data_url,
            clean_unused_assets_for_document,
            update_recent_menu,
            set_menu_locale,
            save_markdown_file,
            export_html_file,
            export_pdf_file,
            list_system_fonts,
            watch_file,
            unwatch_file
        ])
        .run(tauri::generate_context!())
        .expect("error while running Tauri application");
}

fn build_app_menu<R: tauri::Runtime>(app: &tauri::AppHandle<R>) -> tauri::Result<Menu<R>> {
    let labels = menu_labels(MenuLocale::En);
    let about_metadata = AboutMetadata {
        name: Some("Light Markdown Editor".into()),
        version: Some(env!("CARGO_PKG_VERSION").into()),
        comments: Some(env!("CARGO_PKG_DESCRIPTION").into()),
        license: Some(env!("CARGO_PKG_LICENSE").into()),
        ..Default::default()
    };

    let new_file = MenuItem::with_id(app, "file.new", labels.file_new, true, Some("CmdOrCtrl+N"))?;
    let open_file = MenuItem::with_id(app, "file.open", labels.file_open, true, Some("CmdOrCtrl+O"))?;
    let save_file = MenuItem::with_id(app, "file.save", labels.file_save, true, Some("CmdOrCtrl+S"))?;
    let save_as_file = MenuItem::with_id(
        app,
        "file.save_as",
        labels.file_save_as,
        true,
        Some("CmdOrCtrl+Shift+S"),
    )?;
    let export_html_file = MenuItem::with_id(
        app,
        "file.export_html",
        labels.file_export_html,
        true,
        Some("CmdOrCtrl+Shift+E"),
    )?;
    let export_pdf_file = MenuItem::with_id(
        app,
        "file.export_pdf",
        labels.file_export_pdf,
        true,
        Some("CmdOrCtrl+Shift+P"),
    )?;
    let clean_unused_assets = MenuItem::with_id(
        app,
        "file.clean_unused_assets",
        labels.file_clean_unused_assets,
        true,
        None::<&str>,
    )?;
    let download_remote_images = MenuItem::with_id(
        app,
        "file.download_remote_images",
        labels.file_download_remote_images,
        true,
        None::<&str>,
    )?;
    let close_file =
        MenuItem::with_id(app, "file.close", labels.file_close, true, Some("CmdOrCtrl+W"))?;
    let edit_undo = MenuItem::with_id(app, "edit.undo", labels.edit_undo, true, Some("CmdOrCtrl+Z"))?;
    let edit_redo = MenuItem::with_id(
        app,
        "edit.redo",
        labels.edit_redo,
        true,
        Some("CmdOrCtrl+Shift+Z"),
    )?;
    let edit_cut = MenuItem::with_id(app, "edit.cut", labels.edit_cut, true, Some("CmdOrCtrl+X"))?;
    let edit_copy = MenuItem::with_id(app, "edit.copy", labels.edit_copy, true, Some("CmdOrCtrl+C"))?;
    let edit_paste = PredefinedMenuItem::paste(app, Some(labels.edit_paste))?;
    let edit_select_all = MenuItem::with_id(
        app,
        "edit.select_all",
        labels.edit_select_all,
        true,
        Some("CmdOrCtrl+A"),
    )?;
    let find = MenuItem::with_id(app, "edit.find", labels.edit_find, true, Some("CmdOrCtrl+F"))?;
    let replace = MenuItem::with_id(app, "edit.replace", labels.edit_replace, true, Some("CmdOrCtrl+H"))?;

    let format_bold = MenuItem::with_id(app, "format.bold", labels.format_bold, true, Some("CmdOrCtrl+B"))?;
    let format_italic = MenuItem::with_id(app, "format.italic", labels.format_italic, true, Some("CmdOrCtrl+I"))?;
    let format_strikethrough = MenuItem::with_id(
        app,
        "format.strikethrough",
        labels.format_strikethrough,
        true,
        Some("CmdOrCtrl+Shift+X"),
    )?;
    let format_link =
        MenuItem::with_id(app, "format.link", labels.format_link, true, Some("CmdOrCtrl+Shift+K"))?;
    let format_code = MenuItem::with_id(app, "format.code", labels.format_code, true, Some("CmdOrCtrl+E"))?;
    let format_quote =
        MenuItem::with_id(app, "format.quote", labels.format_quote, true, Some("CmdOrCtrl+Shift+."))?;

    let write_mode = MenuItem::with_id(app, "view.write", labels.view_write, true, Some("Alt+1"))?;
    let split_mode = MenuItem::with_id(app, "view.split", labels.view_split, true, Some("Alt+2"))?;
    let read_mode = MenuItem::with_id(app, "view.preview", labels.view_read, true, Some("Alt+3"))?;
    let zoom_in = MenuItem::with_id(app, "view.zoom_in", labels.view_zoom_in, true, Some("CmdOrCtrl+="))?;
    let zoom_out =
        MenuItem::with_id(app, "view.zoom_out", labels.view_zoom_out, true, Some("CmdOrCtrl+-"))?;
    let actual_size = MenuItem::with_id(
        app,
        "view.actual_size",
        labels.view_actual_size,
        true,
        Some("CmdOrCtrl+0"),
    )?;
    let toggle_sidebar = MenuItem::with_id(
        app,
        "view.toggle_sidebar",
        labels.view_toggle_sidebar,
        true,
        Some("CmdOrCtrl+\\"),
    )?;
    let toggle_theme = MenuItem::with_id(
        app,
        "view.toggle_theme",
        labels.view_toggle_theme,
        true,
        Some("CmdOrCtrl+Alt+T"),
    )?;

    let file_menu = Submenu::with_id_and_items(
        app,
        "file.menu",
        labels.file_menu,
        true,
        &[
            &new_file,
            &open_file,
            &PredefinedMenuItem::separator(app)?,
            &Submenu::with_id_and_items(
                app,
                "file.open_recent",
                labels.file_open_recent,
                true,
                &[],
            )?,
            &PredefinedMenuItem::separator(app)?,
            &save_file,
            &save_as_file,
            &export_html_file,
            &export_pdf_file,
            &PredefinedMenuItem::separator(app)?,
            &clean_unused_assets,
            &download_remote_images,
            &PredefinedMenuItem::separator(app)?,
            &close_file,
            #[cfg(not(target_os = "macos"))]
            &PredefinedMenuItem::separator(app)?,
            #[cfg(not(target_os = "macos"))]
            &PredefinedMenuItem::quit(app, None)?,
        ],
    )?;

    let edit_menu = Submenu::with_id_and_items(
        app,
        "edit.menu",
        labels.edit_menu,
        true,
        &[
            &edit_undo,
            &edit_redo,
            &PredefinedMenuItem::separator(app)?,
            &edit_cut,
            &edit_copy,
            &edit_paste,
            &PredefinedMenuItem::separator(app)?,
            &edit_select_all,
            &PredefinedMenuItem::separator(app)?,
            &find,
            &replace,
        ],
    )?;

    let formatting_menu = Submenu::with_id_and_items(
        app,
        "format.menu",
        labels.formatting_menu,
        true,
        &[
            &format_bold,
            &format_italic,
            &format_strikethrough,
            &format_link,
            &format_code,
            &format_quote,
        ],
    )?;

    let view_menu = Submenu::with_id_and_items(
        app,
        "view.menu",
        labels.view_menu,
        true,
        &[
            &write_mode,
            &split_mode,
            &read_mode,
            &PredefinedMenuItem::separator(app)?,
            &zoom_in,
            &zoom_out,
            &actual_size,
            &PredefinedMenuItem::separator(app)?,
            &toggle_sidebar,
            &toggle_theme,
        ],
    )?;

    let help_menu = Submenu::with_id_and_items(
        app,
        "help.menu",
        labels.help_menu,
        true,
        &[&PredefinedMenuItem::about(
            app,
            None,
            Some(about_metadata.clone()),
        )?],
    )?;

    Menu::with_items(
        app,
        &[
            #[cfg(target_os = "macos")]
            &Submenu::with_items(
                app,
                app.package_info().name.clone(),
                true,
                &[
                    &PredefinedMenuItem::about(app, None, Some(about_metadata.clone()))?,
                    &PredefinedMenuItem::separator(app)?,
                    &PredefinedMenuItem::services(app, None)?,
                    &PredefinedMenuItem::separator(app)?,
                    &PredefinedMenuItem::hide(app, None)?,
                    &PredefinedMenuItem::hide_others(app, None)?,
                    &PredefinedMenuItem::show_all(app, None)?,
                    &PredefinedMenuItem::separator(app)?,
                    &PredefinedMenuItem::quit(app, None)?,
                ],
            )?,
            &file_menu,
            &edit_menu,
            &formatting_menu,
            &view_menu,
            &help_menu,
        ],
    )
}

#[tauri::command]
fn open_markdown_file() -> Result<Option<MarkdownFile>, String> {
    let Some(path) = rfd::FileDialog::new()
        .add_filter("Markdown", &["md", "markdown", "txt"])
        .pick_file()
    else {
        return Ok(None);
    };

    read_markdown_file_from_path(path).map(Some)
}

#[tauri::command]
fn open_markdown_file_from_path(path: String) -> Result<Option<MarkdownFile>, String> {
    if path.trim().is_empty() {
        return Ok(None);
    }

    let path = PathBuf::from(path);

    if !path.exists() {
        return Ok(None);
    }

    validate_path_for_read(&path)?;

    read_markdown_file_from_path(path).map(Some)
}

#[tauri::command]
fn update_recent_menu(app: tauri::AppHandle, paths: Vec<String>) -> Result<(), String> {
    let Some(menu) = app.menu() else {
        return Ok(());
    };

    let Some(file_menu_item) = menu.get("file.menu") else {
        return Ok(());
    };

    let Some(file_submenu) = file_menu_item.as_submenu() else {
        return Ok(());
    };

    let Some(recent_submenu_item) = file_submenu.get("file.open_recent") else {
        return Ok(());
    };

    let Some(recent_submenu) = recent_submenu_item.as_submenu() else {
        return Ok(());
    };

    while recent_submenu.remove_at(0).map_err(|error| error.to_string())?.is_some() {}

    for (index, path) in paths.iter().take(10).enumerate() {
        let item = MenuItem::with_id(
            &app,
            format!("file.open_recent.{}", index + 1),
            format_recent_menu_label(path),
            true,
            None::<&str>,
        )
        .map_err(|error| error.to_string())?;

        recent_submenu
            .append(&item)
            .map_err(|error| error.to_string())?;
    }

    Ok(())
}

#[tauri::command]
fn set_menu_locale(app: tauri::AppHandle, locale: String) -> Result<(), String> {
    let Some(menu) = app.menu() else {
        return Ok(());
    };

    let labels = menu_labels(parse_menu_locale(locale.trim()));

    if let Some(file_menu_item) = menu.get("file.menu") {
        if let Some(file_submenu) = file_menu_item.as_submenu() {
            file_submenu
                .set_text(labels.file_menu)
                .map_err(|error| error.to_string())?;
            set_menu_item_text_in_submenu(file_submenu, "file.new", labels.file_new)?;
            set_menu_item_text_in_submenu(file_submenu, "file.open", labels.file_open)?;
            set_menu_item_text_in_submenu(file_submenu, "file.save", labels.file_save)?;
            set_menu_item_text_in_submenu(file_submenu, "file.save_as", labels.file_save_as)?;
            set_menu_item_text_in_submenu(file_submenu, "file.export_html", labels.file_export_html)?;
            set_menu_item_text_in_submenu(file_submenu, "file.export_pdf", labels.file_export_pdf)?;
            set_menu_item_text_in_submenu(
                file_submenu,
                "file.clean_unused_assets",
                labels.file_clean_unused_assets,
            )?;
            set_menu_item_text_in_submenu(
                file_submenu,
                "file.download_remote_images",
                labels.file_download_remote_images,
            )?;
            set_menu_item_text_in_submenu(file_submenu, "file.close", labels.file_close)?;
            set_submenu_text_in_submenu(file_submenu, "file.open_recent", labels.file_open_recent)?;
        }
    }

    if let Some(edit_menu_item) = menu.get("edit.menu") {
        if let Some(edit_submenu) = edit_menu_item.as_submenu() {
            edit_submenu
                .set_text(labels.edit_menu)
                .map_err(|error| error.to_string())?;
            set_menu_item_text_in_submenu(edit_submenu, "edit.undo", labels.edit_undo)?;
            set_menu_item_text_in_submenu(edit_submenu, "edit.redo", labels.edit_redo)?;
            set_menu_item_text_in_submenu(edit_submenu, "edit.cut", labels.edit_cut)?;
            set_menu_item_text_in_submenu(edit_submenu, "edit.copy", labels.edit_copy)?;
            set_menu_item_text_in_submenu(edit_submenu, "edit.select_all", labels.edit_select_all)?;
            set_menu_item_text_in_submenu(edit_submenu, "edit.find", labels.edit_find)?;
            set_menu_item_text_in_submenu(edit_submenu, "edit.replace", labels.edit_replace)?;
        }
    }

    if let Some(format_menu_item) = menu.get("format.menu") {
        if let Some(format_submenu) = format_menu_item.as_submenu() {
            format_submenu
                .set_text(labels.formatting_menu)
                .map_err(|error| error.to_string())?;
            set_menu_item_text_in_submenu(format_submenu, "format.bold", labels.format_bold)?;
            set_menu_item_text_in_submenu(format_submenu, "format.italic", labels.format_italic)?;
            set_menu_item_text_in_submenu(
                format_submenu,
                "format.strikethrough",
                labels.format_strikethrough,
            )?;
            set_menu_item_text_in_submenu(format_submenu, "format.link", labels.format_link)?;
            set_menu_item_text_in_submenu(format_submenu, "format.code", labels.format_code)?;
            set_menu_item_text_in_submenu(format_submenu, "format.quote", labels.format_quote)?;
        }
    }

    if let Some(view_menu_item) = menu.get("view.menu") {
        if let Some(view_submenu) = view_menu_item.as_submenu() {
            view_submenu
                .set_text(labels.view_menu)
                .map_err(|error| error.to_string())?;
            set_menu_item_text_in_submenu(view_submenu, "view.write", labels.view_write)?;
            set_menu_item_text_in_submenu(view_submenu, "view.split", labels.view_split)?;
            set_menu_item_text_in_submenu(view_submenu, "view.preview", labels.view_read)?;
            set_menu_item_text_in_submenu(view_submenu, "view.zoom_in", labels.view_zoom_in)?;
            set_menu_item_text_in_submenu(view_submenu, "view.zoom_out", labels.view_zoom_out)?;
            set_menu_item_text_in_submenu(view_submenu, "view.actual_size", labels.view_actual_size)?;
            set_menu_item_text_in_submenu(
                view_submenu,
                "view.toggle_sidebar",
                labels.view_toggle_sidebar,
            )?;
            set_menu_item_text_in_submenu(view_submenu, "view.toggle_theme", labels.view_toggle_theme)?;
        }
    }

    if let Some(help_menu_item) = menu.get("help.menu") {
        if let Some(help_submenu) = help_menu_item.as_submenu() {
            help_submenu
                .set_text(labels.help_menu)
                .map_err(|error| error.to_string())?;
        }
    }

    Ok(())
}

fn atomic_write(path: &Path, write: impl FnOnce(&mut fs::File) -> io::Result<()>) -> io::Result<()> {
    let parent = path.parent().filter(|p| !p.as_os_str().is_empty()).unwrap_or(Path::new("."));
    let mut temp = tempfile::NamedTempFile::new_in(parent)?;
    let permissions = match fs::symlink_metadata(path) {
        Ok(meta) if meta.is_file() => {
            // Check write access even though rename itself only requires directory access.
            fs::OpenOptions::new().write(true).open(path)?;
            Some(meta.permissions())
        }
        Ok(_) => return Err(io::Error::other("Expected a regular document file")),
        Err(error) if error.kind() == io::ErrorKind::NotFound => None,
        Err(error) => return Err(error),
    };
    write(temp.as_file_mut())?;
    if let Some(mode) = permissions {
        temp.as_file().set_permissions(mode)?;
    }
    temp.as_file().sync_all()?;
    temp.persist(path)?;
    #[cfg(unix)]
    fs::File::open(parent)?.sync_all()?;
    Ok(())
}

#[tauri::command]
fn save_markdown_file(
    path: Option<String>,
    suggested_name: String,
    content: String,
    watcher_state: State<Arc<WatcherState>>,
) -> Result<Option<SavedMarkdownFile>, String> {
    let path = match path {
        Some(path) if !path.trim().is_empty() => PathBuf::from(path),
        _ => {
            let Some(path) = rfd::FileDialog::new()
                .add_filter("Markdown", &["md", "markdown", "txt"])
                .set_file_name(&suggested_name)
                .save_file()
            else {
                return Ok(None);
            };

            path
        }
    };

    validate_path_for_write(&path)?;
    atomic_write(&path, |file| file.write_all(content.as_bytes())).map_err(|error| error.to_string())?;

    watcher::note_self_write(&watcher_state, &path);

    Ok(Some(SavedMarkdownFile {
        name: file_name(&path),
        path: path.to_string_lossy().into_owned(),
    }))
}

#[tauri::command]
fn list_system_fonts() -> Vec<String> {
    let mut names = BTreeSet::new();

    for dir in system_font_dirs() {
        collect_font_families_from_dir(&dir, 0, &mut names);
    }

    names.into_iter().take(500).collect()
}

fn system_font_dirs() -> Vec<PathBuf> {
    let mut dirs = Vec::new();

    #[cfg(target_os = "macos")]
    {
        dirs.push(PathBuf::from("/System/Library/Fonts"));
        dirs.push(PathBuf::from("/System/Library/Fonts/Supplemental"));
        dirs.push(PathBuf::from("/Library/Fonts"));
        if let Some(home) = std::env::var_os("HOME") {
            dirs.push(PathBuf::from(home).join("Library/Fonts"));
        }
    }

    #[cfg(target_os = "windows")]
    {
        if let Some(windir) = std::env::var_os("WINDIR") {
            dirs.push(PathBuf::from(windir).join("Fonts"));
        }
    }

    #[cfg(target_os = "linux")]
    {
        dirs.push(PathBuf::from("/usr/share/fonts"));
        dirs.push(PathBuf::from("/usr/local/share/fonts"));
        if let Some(home) = std::env::var_os("HOME") {
            let home = PathBuf::from(home);
            dirs.push(home.join(".fonts"));
            dirs.push(home.join(".local/share/fonts"));
        }
    }

    dirs
}

fn collect_font_families_from_dir(dir: &Path, depth: usize, names: &mut BTreeSet<String>) {
    if depth > 6 || names.len() >= 500 {
        return;
    }

    let Ok(entries) = fs::read_dir(dir) else {
        return;
    };

    for entry in entries.flatten() {
        let path = entry.path();

        if path.is_dir() {
            collect_font_families_from_dir(&path, depth + 1, names);
            continue;
        }

        if !is_font_file(&path) {
            continue;
        }

        if let Ok(bytes) = fs::read(&path) {
            for name in parse_font_family_names(&bytes) {
                names.insert(name);
            }
        }
    }
}

fn is_font_file(path: &Path) -> bool {
    let Some(extension) = path.extension().and_then(|value| value.to_str()) else {
        return false;
    };

    FONT_EXTENSIONS
        .iter()
        .any(|allowed| extension.eq_ignore_ascii_case(allowed))
}

fn parse_font_family_names(bytes: &[u8]) -> BTreeSet<String> {
    let mut names = BTreeSet::new();

    if bytes.len() >= 12 && &bytes[0..4] == b"ttcf" {
        let Some(count) = read_u32_be(bytes, 8) else {
            return names;
        };

        for index in 0..count.min(64) as usize {
            let offset_index = 12 + index * 4;
            let Some(offset) = read_u32_be(bytes, offset_index) else {
                continue;
            };
            parse_sfnt_family_names(bytes, offset as usize, &mut names);
        }

        return names;
    }

    parse_sfnt_family_names(bytes, 0, &mut names);
    names
}

fn parse_sfnt_family_names(bytes: &[u8], offset: usize, names: &mut BTreeSet<String>) {
    if offset + 12 > bytes.len() {
        return;
    }

    let Some(table_count) = read_u16_be(bytes, offset + 4) else {
        return;
    };
    let table_records_start = offset + 12;

    for index in 0..table_count as usize {
        let record_start = table_records_start + index * 16;
        if record_start + 16 > bytes.len() {
            return;
        }

        if &bytes[record_start..record_start + 4] != b"name" {
            continue;
        }

        let Some(table_offset) = read_u32_be(bytes, record_start + 8) else {
            return;
        };
        let Some(table_length) = read_u32_be(bytes, record_start + 12) else {
            return;
        };
        parse_name_table(bytes, table_offset as usize, table_length as usize, names);
        return;
    }
}

fn parse_name_table(bytes: &[u8], offset: usize, length: usize, names: &mut BTreeSet<String>) {
    if offset + length > bytes.len() || length < 6 {
        return;
    }

    let table = &bytes[offset..offset + length];
    let Some(record_count) = read_u16_be(table, 2) else {
        return;
    };
    let Some(string_offset) = read_u16_be(table, 4) else {
        return;
    };

    for preferred_name_id in [16_u16, 1_u16] {
        for index in 0..record_count as usize {
            let record_start = 6 + index * 12;
            if record_start + 12 > table.len() {
                return;
            }

            let platform_id = read_u16_be(table, record_start).unwrap_or_default();
            let encoding_id = read_u16_be(table, record_start + 2).unwrap_or_default();
            let name_id = read_u16_be(table, record_start + 6).unwrap_or_default();

            if name_id != preferred_name_id {
                continue;
            }

            let Some(value_length) = read_u16_be(table, record_start + 8) else {
                continue;
            };
            let Some(value_offset) = read_u16_be(table, record_start + 10) else {
                continue;
            };
            let start = string_offset as usize + value_offset as usize;
            let end = start + value_length as usize;

            if end > table.len() {
                continue;
            }

            if let Some(name) = decode_font_name(platform_id, encoding_id, &table[start..end]) {
                names.insert(name);
            }
        }

        if !names.is_empty() {
            return;
        }
    }
}

fn decode_font_name(platform_id: u16, encoding_id: u16, bytes: &[u8]) -> Option<String> {
    let decoded = if platform_id == 0 || platform_id == 3 || (platform_id == 2 && encoding_id == 1) {
        decode_utf16_be(bytes)
    } else {
        String::from_utf8_lossy(bytes).into_owned()
    };

    let cleaned = decoded.replace('\0', "").trim().to_string();

    if cleaned.is_empty() || cleaned.starts_with('.') {
        return None;
    }

    Some(cleaned)
}

fn decode_utf16_be(bytes: &[u8]) -> String {
    let units = bytes
        .chunks_exact(2)
        .map(|chunk| u16::from_be_bytes([chunk[0], chunk[1]]));

    String::from_utf16_lossy(&units.collect::<Vec<_>>())
}

fn read_u16_be(bytes: &[u8], offset: usize) -> Option<u16> {
    let slice = bytes.get(offset..offset + 2)?;
    Some(u16::from_be_bytes([slice[0], slice[1]]))
}

fn read_u32_be(bytes: &[u8], offset: usize) -> Option<u32> {
    let slice = bytes.get(offset..offset + 4)?;
    Some(u32::from_be_bytes([slice[0], slice[1], slice[2], slice[3]]))
}

#[tauri::command]
fn export_html_file(
    path: Option<String>,
    suggested_name: String,
    content: String,
) -> Result<Option<SavedHtmlFile>, String> {
    let path = match path {
        Some(path) if !path.trim().is_empty() => {
            let path_buf = normalize_export_html_save_path(PathBuf::from(path));
            validate_export_html_path_for_write(&path_buf)?;
            path_buf
        }
        _ => {
            let Some(path) = rfd::FileDialog::new()
                .add_filter("HTML", &["html", "htm"])
                .set_file_name(&suggested_name)
                .save_file()
            else {
                return Ok(None);
            };

            normalize_export_html_save_path(path)
        }
    };

    validate_export_html_path_for_write(&path)?;
    fs::write(&path, content).map_err(|error| error.to_string())?;

    Ok(Some(SavedHtmlFile {
        name: file_name(&path),
        path: path.to_string_lossy().into_owned(),
    }))
}

#[tauri::command]
fn export_pdf_file(
    path: Option<String>,
    suggested_name: String,
    bytes: Vec<u8>,
) -> Result<Option<SavedPdfFile>, String> {
    let path = match path {
        Some(path) if !path.trim().is_empty() => {
            let path_buf = normalize_export_pdf_save_path(PathBuf::from(path));
            validate_export_pdf_path_for_write(&path_buf)?;
            path_buf
        }
        _ => {
            let Some(path) = rfd::FileDialog::new()
                .add_filter("PDF", &["pdf"])
                .set_file_name(&suggested_name)
                .save_file()
            else {
                return Ok(None);
            };

            normalize_export_pdf_save_path(path)
        }
    };

    validate_export_pdf_path_for_write(&path)?;
    fs::write(&path, bytes).map_err(|error| error.to_string())?;

    Ok(Some(SavedPdfFile {
        name: file_name(&path),
        path: path.to_string_lossy().into_owned(),
    }))
}

#[tauri::command]
fn copy_image_to_assets(
    source_path: String,
    document_path: String,
    target_file_name: String,
) -> Result<SavedImageAsset, String> {
    let source = PathBuf::from(source_path);
    let bytes = fs::read(&source).map_err(|error| error.to_string())?;
    save_image_bytes_to_assets(&document_path, &target_file_name, &bytes)
}

#[tauri::command]
fn save_image_to_assets(
    document_path: String,
    base64_data: String,
    mime_type: Option<String>,
    target_file_name: String,
) -> Result<SavedImageAsset, String> {
    let _mime_type = mime_type;
    let bytes = base64::engine::general_purpose::STANDARD
        .decode(base64_data.as_bytes())
        .map_err(|error| error.to_string())?;
    save_image_bytes_to_assets(&document_path, &target_file_name, &bytes)
}

/// Maximum size (bytes) we will download for a single remote image. Guards
/// against pathological or malicious responses filling the disk.
const MAX_REMOTE_IMAGE_BYTES: usize = 25 * 1024 * 1024;

/// Maps an HTTP `Content-Type` to an allowed image extension, or `None` when
/// the type is not a supported image. Parameters after `;` (e.g. charset) are
/// ignored.
fn image_extension_for_content_type(content_type: &str) -> Option<&'static str> {
    let main = content_type
        .split(';')
        .next()
        .unwrap_or("")
        .trim()
        .to_ascii_lowercase();
    match main.as_str() {
        "image/png" => Some("png"),
        "image/jpeg" | "image/jpg" => Some("jpg"),
        "image/gif" => Some("gif"),
        "image/webp" => Some("webp"),
        "image/bmp" | "image/x-ms-bmp" => Some("bmp"),
        "image/svg+xml" => Some("svg"),
        "image/avif" => Some("avif"),
        _ => None,
    }
}

/// Extracts an allowed image extension from a URL's path component, ignoring
/// any query string or fragment. Returns `None` when absent or unsupported.
fn image_extension_from_url(url: &str) -> Option<&'static str> {
    let path = url
        .split(['?', '#'])
        .next()
        .unwrap_or("")
        .trim_end_matches('/');
    let last_segment = path.rsplit('/').next().unwrap_or("");
    let ext = Path::new(last_segment)
        .extension()
        .and_then(|ext| ext.to_str())?
        .to_ascii_lowercase();
    ALLOWED_IMAGE_EXTENSIONS
        .iter()
        .find(|allowed| **allowed == ext)
        .copied()
}

// Conservative exclusions from the IANA special-purpose registries, including
// IPv6 transition ranges. Only conventional global unicast is used for images.
fn public_image_address(ip: IpAddr) -> bool {
    static EXCLUDED: LazyLock<Vec<ipnet::IpNet>> = LazyLock::new(|| [
        "0.0.0.0/8", "10.0.0.0/8", "100.64.0.0/10", "127.0.0.0/8", "169.254.0.0/16",
        "172.16.0.0/12", "192.0.0.0/24", "192.0.2.0/24", "192.31.196.0/24",
        "192.52.193.0/24", "192.88.99.0/24", "192.168.0.0/16", "192.175.48.0/24",
        "198.18.0.0/15", "198.51.100.0/24", "203.0.113.0/24", "224.0.0.0/4",
        "240.0.0.0/4", "2001::/23", "2001:db8::/32", "2002::/16", "3fff::/20",
    ].iter().map(|net| net.parse().expect("valid network prefix")).collect());
    if let IpAddr::V6(v6) = ip {
        if v6.segments()[0] >> 13 != 1 { return false; } // 2000::/3
    }
    !EXCLUDED.iter().any(|net| net.contains(&ip))
}

#[derive(Debug)]
struct PublicImageResolver;

impl Resolver for PublicImageResolver {
    fn resolve(
        &self,
        uri: &ureq::http::Uri,
        config: &ureq::config::Config,
        timeout: NextTimeout,
    ) -> Result<ResolvedSocketAddrs, ureq::Error> {
        let addresses = DefaultResolver::default().resolve(uri, config, timeout)?;
        if addresses.is_empty() || addresses.iter().any(|addr| !public_image_address(addr.ip())) {
            return Err(io::Error::new(io::ErrorKind::PermissionDenied, "Expected a public image host").into());
        }
        Ok(addresses)
    }
}

/// Downloads a remote http(s) image into the document's scoped assets folder.
///
/// The request is made from the Rust process, so it bypasses the webview CSP
/// (`img-src` forbids remote https) and Tauri's HTTP allow-list. The saved
/// asset becomes a local relative path the preview can render via data URL.
#[tauri::command]
fn download_remote_image(
    document_path: String,
    url: String,
    file_stem: String,
) -> Result<SavedImageAsset, String> {
    let trimmed = url.trim();
    let lowered = trimmed.to_ascii_lowercase();
    if !(lowered.starts_with("http://") || lowered.starts_with("https://")) {
        return Err("Only http and https image URLs can be downloaded".to_string());
    }

    let config = ureq::Agent::config_builder()
        .proxy(None)
        .timeout_connect(Some(std::time::Duration::from_secs(15)))
        .timeout_recv_body(Some(std::time::Duration::from_secs(30)))
        .timeout_recv_response(Some(std::time::Duration::from_secs(30)))
        .build();
    let agent = ureq::Agent::with_parts(config, DefaultConnector::default(), PublicImageResolver);

    let response = agent
        .get(trimmed)
        .call()
        .map_err(|error| format!("Download failed: {error}"))?;

    let content_type_ext = image_extension_for_content_type(response.body().mime_type().unwrap_or_default());
    if content_type_ext.is_none() {
        return Err(format!(
            "Remote resource is not a supported image (Content-Type: {})",
            response.body().mime_type().unwrap_or_default()
        ));
    }

    let mut bytes: Vec<u8> = Vec::new();
    let mut reader = response.into_body().into_reader().take((MAX_REMOTE_IMAGE_BYTES + 1) as u64);
    reader
        .read_to_end(&mut bytes)
        .map_err(|error| error.to_string())?;
    if bytes.len() > MAX_REMOTE_IMAGE_BYTES {
        return Err("Remote image exceeds the maximum allowed size".to_string());
    }
    if bytes.is_empty() {
        return Err("Remote image is empty".to_string());
    }

    let extension = content_type_ext
        .or_else(|| image_extension_from_url(trimmed))
        .unwrap_or("png");
    let stem = sanitize_asset_segment(&file_stem);
    let target_file_name = format!("{stem}.{extension}");

    save_image_bytes_to_assets(&document_path, &target_file_name, &bytes)
}

#[tauri::command]
fn read_image_as_data_url(document_path: String, path: String) -> Result<String, String> {
    let image_path = PathBuf::from(path);
    let document = Path::new(&document_path);
    let parent = document.parent().ok_or("Document has no directory")?;
    let relative = image_path.strip_prefix(parent).map_err(|_| "Image is outside the document directory")?;
    if relative.components().any(|part| part == std::path::Component::ParentDir) {
        return Err("Image is outside the document directory".into());
    }
    validate_path_for_read(document)?;
    let document = document.canonicalize().map_err(|error| error.to_string())?;
    let directory = document.parent().ok_or("Document has no directory")?;
    let resolved = image_path.canonicalize().map_err(|error| error.to_string())?;
    if !resolved.starts_with(directory) {
        return Err("Image is outside the document directory".into());
    }
    if !has_allowed_image_extension(&image_path) {
        return Err("Unsupported image file type".to_string());
    }

    let metadata = fs::symlink_metadata(&image_path).map_err(|error| error.to_string())?;
    if metadata.file_type().is_symlink() {
        return Err("Symlinks are not allowed".to_string());
    }
    if !metadata.is_file() {
        return Err("Not a regular file".to_string());
    }

    let bytes = fs::read(&resolved).map_err(|error| error.to_string())?;
    let mime = mime_type_for_image_path(&image_path);
    let encoded = base64::engine::general_purpose::STANDARD.encode(bytes);
    Ok(format!("data:{mime};base64,{encoded}"))
}

#[tauri::command]
fn clean_unused_assets_for_document(
    document_path: String,
    referenced_sources: Vec<String>,
) -> Result<CleanedAssetsResult, String> {
    let markdown_path = PathBuf::from(document_path);
    validate_path_for_write(&markdown_path)?;

    let (document_dir, scoped_assets_dir, _) =
        resolve_document_asset_scope(&markdown_path)?;

    if !scoped_assets_dir.exists() {
        return Ok(CleanedAssetsResult {
            moved_count: 0,
            moved_files: vec![],
        });
    }

    let meta = fs::symlink_metadata(&scoped_assets_dir).map_err(|error| error.to_string())?;
    if meta.file_type().is_symlink() {
        return Err("Assets directory symlinks are not allowed".to_string());
    }
    if !meta.is_dir() {
        return Err("Assets path is not a directory".to_string());
    }

    let mut referenced_absolute: HashSet<PathBuf> = HashSet::new();
    for source in referenced_sources {
        let candidate = document_dir.join(source.replace('\\', "/"));
        if let Ok(path) = candidate.canonicalize() {
            referenced_absolute.insert(path);
        }
    }

    let mut moved_files: Vec<String> = vec![];
    for entry in fs::read_dir(&scoped_assets_dir).map_err(|error| error.to_string())? {
        let entry = entry.map_err(|error| error.to_string())?;
        let entry_path = entry.path();
        let entry_meta = fs::symlink_metadata(&entry_path).map_err(|error| error.to_string())?;

        if entry_meta.file_type().is_symlink() || !entry_meta.is_file() {
            continue;
        }

        if !referenced_absolute.contains(&entry_path.canonicalize().map_err(|error| error.to_string())?) {
            trash::delete(&entry_path).map_err(|error| error.to_string())?;
            moved_files.push(entry_path.to_string_lossy().into_owned());
        }
    }

    Ok(CleanedAssetsResult {
        moved_count: moved_files.len(),
        moved_files,
    })
}

#[tauri::command]
fn watch_file(path: String, watcher_state: State<Arc<WatcherState>>) -> Result<(), String> {
    if path.trim().is_empty() {
        return Ok(());
    }
    watcher::watch(&watcher_state, &PathBuf::from(path))
}

#[tauri::command]
fn unwatch_file(path: String, watcher_state: State<Arc<WatcherState>>) -> Result<(), String> {
    if path.trim().is_empty() {
        return Ok(());
    }
    watcher::unwatch(&watcher_state, &PathBuf::from(path))
}

fn read_markdown_file_from_path(path: PathBuf) -> Result<MarkdownFile, String> {
    let content = fs::read_to_string(&path).map_err(|error| error.to_string())?;

    Ok(MarkdownFile {
        name: file_name(&path),
        path: path.to_string_lossy().into_owned(),
        content,
    })
}

fn file_name(path: &PathBuf) -> String {
    path.file_name()
        .and_then(|name| name.to_str())
        .unwrap_or("Untitled.md")
        .to_string()
}

fn save_image_bytes_to_assets(
    document_path: &str,
    target_file_name: &str,
    bytes: &[u8],
) -> Result<SavedImageAsset, String> {
    let markdown_path = PathBuf::from(document_path);
    validate_path_for_write(&markdown_path)?;

    let file_name = Path::new(target_file_name)
        .file_name()
        .and_then(|name| name.to_str())
        .ok_or_else(|| "Invalid image file name".to_string())?;

    let (_document_dir, assets_dir, assets_prefix) = resolve_document_asset_scope(&markdown_path)?;
    fs::create_dir_all(&assets_dir).map_err(|error| error.to_string())?;

    let absolute_path = unique_asset_path(&assets_dir, file_name);
    fs::write(&absolute_path, bytes).map_err(|error| error.to_string())?;

    let final_file_name = absolute_path
        .file_name()
        .and_then(|name| name.to_str())
        .ok_or_else(|| "Invalid saved image path".to_string())?;

    Ok(SavedImageAsset {
        file_name: final_file_name.to_string(),
        relative_path: format!("{assets_prefix}/{final_file_name}"),
        absolute_path: absolute_path.to_string_lossy().into_owned(),
    })
}

fn unique_asset_path(assets_dir: &Path, file_name: &str) -> PathBuf {
    let candidate = assets_dir.join(file_name);

    if !candidate.exists() {
        return candidate;
    }

    let stem = Path::new(file_name)
        .file_stem()
        .and_then(|name| name.to_str())
        .unwrap_or("image");
    let extension = Path::new(file_name)
        .extension()
        .and_then(|ext| ext.to_str())
        .unwrap_or("");

    for index in 2..10_000 {
        let next_name = if extension.is_empty() {
            format!("{stem}-{index}")
        } else {
            format!("{stem}-{index}.{extension}")
        };
        let next_candidate = assets_dir.join(next_name);

        if !next_candidate.exists() {
            return next_candidate;
        }
    }

    assets_dir.join(file_name)
}

fn resolve_document_asset_scope(markdown_path: &Path) -> Result<(PathBuf, PathBuf, String), String> {
    let document_dir = markdown_path
        .parent()
        .ok_or_else(|| "Document path does not have a parent directory".to_string())?
        .to_path_buf();
    use sha2::{Digest, Sha256};
    let name = markdown_path.file_name()
        .and_then(|name| name.to_str())
        .ok_or_else(|| "Invalid document file name".to_string())?;
    // The dot keeps this namespace disjoint from every legacy sanitized stem.
    use std::fmt::Write as _;
    let mut scoped_asset_name = String::from("doc.");
    for byte in Sha256::digest(name.as_bytes()) {
        write!(scoped_asset_name, "{byte:02x}").expect("writing to a String cannot fail");
    }
    for directory in [document_dir.join("assets"), document_dir.join("assets").join(&scoped_asset_name)] {
        match fs::symlink_metadata(&directory) {
            Ok(metadata) if !metadata.is_dir() => return Err("Expected a regular assets directory".into()),
            Err(error) if error.kind() != std::io::ErrorKind::NotFound => return Err(error.to_string()),
            _ => {}
        }
    }
    let scoped_assets_prefix = format!("assets/{}", scoped_asset_name);
    let scoped_assets_dir = document_dir.join("assets").join(&scoped_asset_name);
    Ok((document_dir, scoped_assets_dir, scoped_assets_prefix))
}

fn sanitize_asset_segment(value: &str) -> String {
    let mut out = String::new();
    for ch in value.chars() {
        if ch.is_ascii_alphanumeric() || ch == '-' || ch == '_' {
            out.push(ch);
        } else if ch.is_whitespace() || ch == '.' {
            out.push('-');
        }
    }

    let trimmed = out.trim_matches('-');
    if trimmed.is_empty() {
        "document".to_string()
    } else {
        trimmed.to_string()
    }
}

fn mime_type_for_image_path(path: &Path) -> &'static str {
    match path
        .extension()
        .and_then(|ext| ext.to_str())
        .map(|ext| ext.to_ascii_lowercase())
        .as_deref()
    {
        Some("png") => "image/png",
        Some("jpg") | Some("jpeg") => "image/jpeg",
        Some("gif") => "image/gif",
        Some("webp") => "image/webp",
        Some("bmp") => "image/bmp",
        Some("svg") => "image/svg+xml",
        Some("avif") => "image/avif",
        _ => "application/octet-stream",
    }
}

fn format_recent_menu_label(path: &str) -> String {
    let path_buf = PathBuf::from(path);
    let file_name = file_name(&path_buf);
    let escaped_file_name = escape_menu_mnemonic(&file_name);
    let escaped_path = escape_menu_mnemonic(path);
    format!("{escaped_file_name} — {escaped_path}")
}

fn escape_menu_mnemonic(value: &str) -> String {
    value.replace('&', "&&")
}

fn set_submenu_text_in_submenu<R: tauri::Runtime>(
    submenu: &Submenu<R>,
    id: &str,
    text: &str,
) -> Result<(), String> {
    let Some(item) = submenu.get(id) else {
        return Ok(());
    };
    let Some(child_submenu) = item.as_submenu() else {
        return Ok(());
    };
    child_submenu
        .set_text(text)
        .map_err(|error| error.to_string())
}

fn set_menu_item_text_in_submenu<R: tauri::Runtime>(
    submenu: &Submenu<R>,
    id: &str,
    text: &str,
) -> Result<(), String> {
    let Some(item) = submenu.get(id) else {
        return Ok(());
    };
    let Some(menu_item) = item.as_menuitem() else {
        return Ok(());
    };
    menu_item.set_text(text).map_err(|error| error.to_string())
}

#[cfg(test)]
mod asset_scope_tests {
    use super::*;

    #[test]
    fn scopes_include_unicode_and_extension_and_exclude_legacy_names() {
        let scopes: HashSet<_> = ["周报.md", "会议.md", "周报.txt", "a b.md", "a-b.md"]
            .iter()
            .map(|name| resolve_document_asset_scope(&Path::new("docs").join(name)).unwrap().1)
            .collect();
        assert_eq!(scopes.len(), 5);
        assert!(scopes.contains(&Path::new("docs/assets").join("doc.34f9b7e75cfd9bd76744d21b15f0788cb9410bf514dd83672b6c46302ce731cf")));
        for path in scopes {
            let name = path.file_name().unwrap().to_str().unwrap();
            assert_ne!(name, sanitize_asset_segment(name));
        }
    }
}

#[cfg(test)]
mod document_safety_tests {
    use super::*;

    #[test]
    fn atomic_save_only_replaces_a_complete_document() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("note.md");
        fs::write(&path, "original").unwrap();
        let failed = atomic_write(&path, |file| {
            file.write_all(b"partial")?;
            Err(io::Error::other("interrupted"))
        });
        assert!(failed.is_err());
        assert_eq!(fs::read(&path).unwrap(), b"original");
        assert_eq!(fs::read_dir(dir.path()).unwrap().count(), 1);
        atomic_write(&path, |file| file.write_all(b"complete")).unwrap();
        assert_eq!(fs::read(&path).unwrap(), b"complete");
    }

    #[test]
    fn image_reads_are_scoped_to_the_document() {
        let dir = tempfile::tempdir().unwrap();
        let doc_dir = dir.path().join("docs");
        fs::create_dir(&doc_dir).unwrap();
        let document = doc_dir.join("note.md");
        fs::write(&document, "").unwrap();
        let read = |path: PathBuf| read_image_as_data_url(
            document.to_str().unwrap().into(), path.to_str().unwrap().into()
        );
        for parent in [doc_dir.as_path(), dir.path()] {
            fs::write(parent.join("photo.png"), b"fixture").unwrap();
        }
        assert!(read(doc_dir.join("photo.png")).is_ok());
        assert!(read(doc_dir.join("../photo.png")).is_err());
        #[cfg(unix)]
        {
            std::os::unix::fs::symlink(dir.path(), doc_dir.join("linked")).unwrap();
            assert!(read(doc_dir.join("linked/photo.png")).is_err());
        }
    }

    #[test]
    fn downloads_only_connect_to_public_addresses() {
        let config = ureq::Agent::config_builder().proxy(None).build();
        let resolve = |host: &str| {
            let uri = format!("https://{host}/").parse().unwrap();
            PublicImageResolver.resolve(&uri, &config, NextTimeout::default())
        };
        for host in ["127.0.0.1:80", "10.0.0.1:80", "169.254.1.1:80", "100.64.0.1:80",
                     "[::1]:80", "[::ffff:127.0.0.1]:80", "[fc00::1]:80", "[2002::1]:80"] {
            assert!(resolve(host).is_err(), "{host}");
        }
        for host in ["1.1.1.1:443", "[2606:4700:4700::1111]:443"] {
            assert!(resolve(host).is_ok());
        }
    }
}
