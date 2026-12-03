//! Dosya erişimi.
//!
//! Arayüz (WebView) diske doğrudan yol vererek yazamaz. Dosya pencereleri
//! burada, Rust tarafında açılır ve kullanıcının seçtiği yol bir izin listesine
//! eklenir. Yazma komutları yalnızca bu listedeki yollara ve işlemin türüne
//! uygun uzantılara izin verir. Böylece arayüzde olası bir açık (ör. kötü
//! niyetli bir dosyadan gelen betik) diske keyfi dosya yazamaz.

use devrem_core::{Document, DocumentError};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use tauri::{AppHandle, State, WebviewWindow};
use tauri_plugin_dialog::DialogExt;

/// Açılabilecek en büyük `.dvrm` dosyası.
const MAX_DOCUMENT_BYTES: u64 = 20 * 1024 * 1024;

/// PNG dosya imzası.
const PNG_SIGNATURE: &[u8] = b"\x89PNG\r\n\x1a\n";

/// Dosya türü: pencere süzgeci, uzantı ve izinli yazma komutu bunu belirler.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum FileKind {
    Document,
    Spice,
    Png,
    Svg,
    Csv,
}

impl FileKind {
    fn extension(self) -> &'static str {
        match self {
            Self::Document => "dvrm",
            Self::Spice => "cir",
            Self::Png => "png",
            Self::Svg => "svg",
            Self::Csv => "csv",
        }
    }

    fn filter_name(self) -> &'static str {
        match self {
            Self::Document => "Devrem",
            Self::Spice => "SPICE netlist",
            Self::Png => "PNG",
            Self::Svg => "SVG",
            Self::Csv => "CSV",
        }
    }

    /// Bu türden bir dosyaya metin olarak yazılabilir mi?
    fn is_text_export(self) -> bool {
        matches!(self, Self::Spice | Self::Svg | Self::Csv)
    }
}

/// Kullanıcının dosya penceresinde seçtiği yollar ve türleri.
#[derive(Debug, Default)]
pub struct FileGrants(Mutex<HashMap<PathBuf, FileKind>>);

impl FileGrants {
    fn grant(&self, path: PathBuf, kind: FileKind) {
        self.0
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .insert(path, kind);
    }

    /// Yol izinliyse türünü döner. Uzantı ayrıca denetlenir; izin listesi
    /// yalnızca uzantısı türüne uyan yolları içerse de ikinci bir güvence.
    fn check(
        &self,
        path: &Path,
        allowed: impl Fn(FileKind) -> bool,
    ) -> Result<FileKind, DocumentError> {
        let kind = self
            .0
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .get(path)
            .copied()
            .ok_or(DocumentError::NotPermitted)?;
        if allowed(kind) && has_extension(path, kind.extension()) {
            Ok(kind)
        } else {
            Err(DocumentError::NotPermitted)
        }
    }
}

fn has_extension(path: &Path, extension: &str) -> bool {
    path.extension()
        .and_then(|e| e.to_str())
        .is_some_and(|e| e.eq_ignore_ascii_case(extension))
}

/// Uzantısı eksikse ekler (ör. kullanıcı "devre" yazdıysa "devre.dvrm").
fn with_extension(path: PathBuf, extension: &str) -> PathBuf {
    if has_extension(&path, extension) {
        path
    } else {
        let mut name = path.into_os_string();
        name.push(".");
        name.push(extension);
        PathBuf::from(name)
    }
}

fn io_error(e: impl ToString) -> DocumentError {
    DocumentError::Io {
        message: e.to_string(),
    }
}

/// Dosya adında Windows'un kabul etmediği karakterleri temizler.
fn sanitize_file_name(name: &str) -> String {
    let clean: String = name
        .chars()
        .map(|c| {
            if matches!(c, '<' | '>' | ':' | '"' | '/' | '\\' | '|' | '?' | '*') || c.is_control() {
                '_'
            } else {
                c
            }
        })
        .take(120)
        .collect();
    let clean = clean.trim().trim_end_matches('.').to_owned();
    if clean.is_empty() {
        "Devrem".into()
    } else {
        clean
    }
}

fn read_document(path: &Path) -> Result<Document, DocumentError> {
    let file = std::fs::File::open(path).map_err(io_error)?;
    if file.metadata().map_err(io_error)?.len() > MAX_DOCUMENT_BYTES {
        return Err(DocumentError::TooLarge {
            limit_mb: MAX_DOCUMENT_BYTES / (1024 * 1024),
        });
    }
    let mut text = String::new();
    // Okuma sırasında dosya büyürse diye üst sınır burada da uygulanır.
    file.take(MAX_DOCUMENT_BYTES + 1)
        .read_to_string(&mut text)
        .map_err(io_error)?;
    if text.len() as u64 > MAX_DOCUMENT_BYTES {
        return Err(DocumentError::TooLarge {
            limit_mb: MAX_DOCUMENT_BYTES / (1024 * 1024),
        });
    }
    Document::from_json(&text)
}

/// Açılan belge ve yolu.
#[derive(Debug, Serialize)]
pub struct OpenedDocument {
    path: PathBuf,
    document: Document,
}

/// "Aç" penceresini gösterir ve seçilen `.dvrm` dosyasını okur.
#[tauri::command]
pub async fn pick_open_document(
    app: AppHandle,
    window: WebviewWindow,
    grants: State<'_, FileGrants>,
) -> Result<Option<OpenedDocument>, DocumentError> {
    let kind = FileKind::Document;
    let Some(picked) = app
        .dialog()
        .file()
        .set_parent(&window)
        .add_filter(kind.filter_name(), &[kind.extension()])
        .blocking_pick_file()
    else {
        return Ok(None);
    };
    let path = picked.into_path().map_err(io_error)?;
    if !has_extension(&path, kind.extension()) {
        return Err(DocumentError::NotPermitted);
    }
    let document = read_document(&path)?;
    // Açılan belge daha sonra aynı yola kaydedilebilir (Ctrl+S).
    grants.grant(path.clone(), kind);
    Ok(Some(OpenedDocument { path, document }))
}

/// "Kaydet" penceresini gösterir; seçilen yolu izin listesine ekleyip döner.
#[tauri::command]
pub async fn pick_save_path(
    app: AppHandle,
    window: WebviewWindow,
    grants: State<'_, FileGrants>,
    kind: FileKind,
    file_name: String,
) -> Result<Option<PathBuf>, DocumentError> {
    let file_name = format!("{}.{}", sanitize_file_name(&file_name), kind.extension());
    let Some(picked) = app
        .dialog()
        .file()
        .set_parent(&window)
        .add_filter(kind.filter_name(), &[kind.extension()])
        .set_file_name(file_name)
        .blocking_save_file()
    else {
        return Ok(None);
    };
    let path = with_extension(picked.into_path().map_err(io_error)?, kind.extension());
    grants.grant(path.clone(), kind);
    Ok(Some(path))
}

#[tauri::command]
pub fn save_document(
    grants: State<'_, FileGrants>,
    path: PathBuf,
    document: Document,
) -> Result<(), DocumentError> {
    grants.check(&path, |k| k == FileKind::Document)?;
    std::fs::write(&path, document.to_json()).map_err(io_error)
}

/// Metin dosyası yazar (SPICE, SVG, CSV).
#[tauri::command]
pub fn write_text_file(
    grants: State<'_, FileGrants>,
    path: PathBuf,
    contents: String,
) -> Result<(), DocumentError> {
    grants.check(&path, FileKind::is_text_export)?;
    std::fs::write(&path, contents).map_err(io_error)
}

/// Base64 ile kodlanmış PNG yazar. İçeriğin gerçekten PNG olduğu denetlenir.
#[tauri::command]
pub fn write_binary_file(
    grants: State<'_, FileGrants>,
    path: PathBuf,
    base64: String,
) -> Result<(), DocumentError> {
    use base64::Engine;
    grants.check(&path, |k| k == FileKind::Png)?;
    let bytes = base64::engine::general_purpose::STANDARD
        .decode(base64)
        .map_err(io_error)?;
    if !bytes.starts_with(PNG_SIGNATURE) {
        return Err(DocumentError::NotPermitted);
    }
    std::fs::write(&path, bytes).map_err(io_error)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ungranted_paths_are_rejected() {
        let grants = FileGrants::default();
        let path = Path::new(
            r"C:\Users\x\AppData\Roaming\Microsoft\Windows\Start Menu\Programs\Startup\a.cir",
        );
        assert_eq!(
            grants.check(path, FileKind::is_text_export),
            Err(DocumentError::NotPermitted)
        );
    }

    #[test]
    fn granted_path_is_limited_to_its_kind() {
        let grants = FileGrants::default();
        let path = PathBuf::from(r"C:\devre.svg");
        grants.grant(path.clone(), FileKind::Svg);
        assert_eq!(
            grants.check(&path, FileKind::is_text_export),
            Ok(FileKind::Svg)
        );
        // SVG yolu PNG ya da belge olarak yazılamaz.
        assert!(grants.check(&path, |k| k == FileKind::Png).is_err());
        assert!(grants.check(&path, |k| k == FileKind::Document).is_err());
    }

    #[test]
    fn extension_must_match_kind() {
        let grants = FileGrants::default();
        let path = PathBuf::from(r"C:\devre.bat");
        grants.grant(path.clone(), FileKind::Csv);
        assert!(grants.check(&path, FileKind::is_text_export).is_err());
    }

    #[test]
    fn missing_extension_is_appended() {
        assert_eq!(
            with_extension(PathBuf::from(r"C:\a\devre"), "dvrm"),
            PathBuf::from(r"C:\a\devre.dvrm")
        );
        assert_eq!(
            with_extension(PathBuf::from(r"C:\a\devre.DVRM"), "dvrm"),
            PathBuf::from(r"C:\a\devre.DVRM")
        );
        assert_eq!(
            with_extension(PathBuf::from(r"C:\a\x.bat"), "csv"),
            PathBuf::from(r"C:\a\x.bat.csv")
        );
    }

    #[test]
    fn file_names_are_sanitized() {
        assert_eq!(sanitize_file_name(r"..\..\Startup\x"), ".._.._Startup_x");
        assert_eq!(sanitize_file_name("  "), "Devrem");
        assert_eq!(sanitize_file_name("RC devre."), "RC devre");
    }

    #[test]
    fn oversized_documents_are_rejected() {
        let dir = std::env::temp_dir().join(format!("devrem-test-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("big.dvrm");
        let file = std::fs::File::create(&path).unwrap();
        file.set_len(MAX_DOCUMENT_BYTES + 1).unwrap();
        drop(file);
        assert!(matches!(
            read_document(&path),
            Err(DocumentError::TooLarge { .. })
        ));
        std::fs::remove_dir_all(&dir).ok();
    }
}
