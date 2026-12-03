use super::media::MediaManager;
use super::paths::AppPaths;
use crate::commands::vault_commands::AppState;
use std::path::{Path, PathBuf};
use tauri::http::{header, Request, Response, StatusCode};
use tauri::{AppHandle, Manager, Runtime};

pub struct LocalFileProtocol;

impl LocalFileProtocol {
    fn guess_mime(path: &Path) -> &'static str {
        let logical = MediaManager::logical_path_for(path);
        match logical
            .extension()
            .and_then(|ext| ext.to_str())
            .map(|s| s.to_lowercase())
            .as_deref()
        {
            Some("jpg") | Some("jpeg") => "image/jpeg",
            Some("png") => "image/png",
            Some("webp") => "image/webp",
            Some("gif") => "image/gif",
            Some("bmp") => "image/bmp",
            Some("ico") => "image/x-icon",
            Some("pdf") => "application/pdf",
            _ => "application/octet-stream",
        }
    }

    /// Parses a `local-file://` URI into a filesystem path and thumbnail flag.
    pub fn resolve_file_path(uri: &tauri::http::Uri) -> (PathBuf, bool) {
        let uri_str = uri.to_string();
        let is_thumb = uri_str.contains("thumb=1")
            || uri.query().is_some_and(|q| q.contains("thumb=1"));

        let path_part = uri_str.split('?').next().unwrap_or(&uri_str);
        let mut cleaned = path_part;
        loop {
            if let Some(rest) = cleaned.strip_prefix("http://local-file.localhost/") {
                cleaned = rest;
            } else if let Some(rest) = cleaned.strip_prefix("http://local-file.localhost") {
                cleaned = rest;
            } else if let Some(rest) = cleaned.strip_prefix("https://local-file.localhost/") {
                cleaned = rest;
            } else if let Some(rest) = cleaned.strip_prefix("https://local-file.localhost") {
                cleaned = rest;
            } else if let Some(rest) = cleaned.strip_prefix("local-file:") {
                cleaned = rest;
            } else if let Some(rest) = cleaned.strip_prefix("file:") {
                cleaned = rest;
            } else if let Some(rest) = cleaned.strip_prefix("//localhost/") {
                cleaned = rest;
            } else if let Some(rest) = cleaned.strip_prefix("//localhost") {
                cleaned = rest;
            } else if let Some(rest) = cleaned.strip_prefix('/') {
                cleaned = rest;
            } else {
                break;
            }
        }

        let decoded = percent_encoding::percent_decode_str(cleaned)
            .decode_utf8_lossy()
            .to_string();

        #[cfg(not(target_os = "windows"))]
        let target = PathBuf::from(format!("/{}", decoded));

        #[cfg(target_os = "windows")]
        let target = PathBuf::from(decoded);

        (target, is_thumb)
    }

    fn text_response(status: StatusCode, msg: &str) -> Response<Vec<u8>> {
        Response::builder()
            .status(status)
            .header(header::CONTENT_TYPE, "text/plain")
            .header(header::CACHE_CONTROL, "no-store")
            .body(msg.as_bytes().to_vec())
            .unwrap()
    }

    /// Serves encrypted vault photos and documents strictly from confined app directories
    /// while the vault is unlocked. Rejects arbitrary host paths and locked-vault reads.
    pub fn handle_request<R: Runtime>(
        app_handle: &AppHandle<R>,
        req: Request<Vec<u8>>,
    ) -> Response<Vec<u8>> {
        if req.method() == "OPTIONS" {
            return Response::builder()
                .status(StatusCode::NO_CONTENT)
                .header(header::CACHE_CONTROL, "no-store")
                .body(Vec::new())
                .unwrap();
        }

        let app_state = app_handle.state::<AppState>();
        let Ok(vault) = app_state.vault.lock() else {
            return Self::text_response(StatusCode::INTERNAL_SERVER_ERROR, "Vault lock error");
        };
        if vault.is_locked() {
            return Self::text_response(StatusCode::FORBIDDEN, "Vault is locked");
        }

        let (requested_path, is_thumb) = Self::resolve_file_path(req.uri());

        // Fast-path for thumbnail requests if an encrypted thumbnail already exists.
        if is_thumb {
            if let Some(fname) = requested_path.file_name().and_then(|f| f.to_str()) {
                if let Ok(safe) = AppPaths::sanitize_filename(fname) {
                    let logical_name = safe.strip_suffix(".avenc").unwrap_or(&safe);
                    let thumb_candidate = AppPaths::get_photos_dir()
                        .join(format!("thumb_{}.avenc", logical_name));
                    if thumb_candidate.exists()
                        && AppPaths::is_allowed_media_path(&thumb_candidate)
                    {
                        if let Ok((bytes, _)) = MediaManager::read_media_bytes(&vault, &thumb_candidate) {
                            return Response::builder()
                                .status(StatusCode::OK)
                                .header(header::CONTENT_TYPE, "image/png")
                                .header(header::CACHE_CONTROL, "private, no-store")
                                .body(bytes)
                                .unwrap();
                        }
                    }
                }
            }
        }

        let Ok((bytes, logical)) = MediaManager::read_media_bytes(&vault, &requested_path) else {
            return Self::text_response(StatusCode::NOT_FOUND, "Attachment not found");
        };

        // Generate encrypted thumbnail on demand if requested for an image without one yet.
        if is_thumb {
            if let Ok(img) = image::load_from_memory(&bytes) {
                let thumb = img.thumbnail(200, 200);
                let mut buf = std::io::Cursor::new(Vec::new());
                if thumb.write_to(&mut buf, image::ImageFormat::Png).is_ok() {
                    let thumb_bytes = buf.into_inner();
                    if let Some(fname) = logical.file_name().and_then(|f| f.to_str()) {
                        if let Ok(safe) = AppPaths::sanitize_filename(fname) {
                            let thumb_enc = AppPaths::get_photos_dir()
                                .join(format!("thumb_{}.avenc", safe));
                            if let Ok(enc) = vault.encrypt_bytes(&thumb_bytes) {
                                let _ = std::fs::write(thumb_enc, enc);
                            }
                        }
                    }
                    return Response::builder()
                        .status(StatusCode::OK)
                        .header(header::CONTENT_TYPE, "image/png")
                        .header(header::CACHE_CONTROL, "private, no-store")
                        .body(thumb_bytes)
                        .unwrap();
                }
            }
        }

        let mime = Self::guess_mime(&logical);
        Response::builder()
            .status(StatusCode::OK)
            .header(header::CONTENT_TYPE, mime)
            .header(header::CACHE_CONTROL, "private, no-store")
            .body(bytes)
            .unwrap()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_resolve_localhost_uri() {
        let uri: tauri::http::Uri =
            "local-file://localhost/tmp/armoryvault_test/photos/firearm_1.jpeg?thumb=1"
                .parse()
                .unwrap();
        let (path, is_thumb) = LocalFileProtocol::resolve_file_path(&uri);
        assert_eq!(
            path,
            PathBuf::from("/tmp/armoryvault_test/photos/firearm_1.jpeg")
        );
        assert!(is_thumb);
    }

    #[test]
    fn test_resolve_percent_encoded_uri() {
        let uri: tauri::http::Uri =
            "local-file://localhost/tmp/Application%20Support/ArmoryVault/photos/pic_1.png"
                .parse()
                .unwrap();
        let (path, is_thumb) = LocalFileProtocol::resolve_file_path(&uri);
        assert_eq!(
            path,
            PathBuf::from("/tmp/Application Support/ArmoryVault/photos/pic_1.png")
        );
        assert!(!is_thumb);
    }

    #[test]
    fn test_guess_mime_handles_avenc_suffix() {
        assert_eq!(
            LocalFileProtocol::guess_mime(Path::new("pic.jpg.avenc")),
            "image/jpeg"
        );
        assert_eq!(
            LocalFileProtocol::guess_mime(Path::new("pic.png.avenc")),
            "image/png"
        );
        assert_eq!(
            LocalFileProtocol::guess_mime(Path::new("stamp.pdf.avenc")),
            "application/pdf"
        );
    }
}
