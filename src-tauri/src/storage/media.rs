use super::paths::AppPaths;
use crate::crypto::{VaultCrypto, ATTACHMENT_MAGIC};
use std::fs;
use std::path::{Path, PathBuf};

pub const ENCRYPTED_EXT: &str = "avenc";
const PHOTO_ALLOWED_EXTENSIONS: &[&str] = &["jpg", "jpeg", "png", "webp", "gif", "bmp"];
const DOCUMENT_ALLOWED_EXTENSIONS: &[&str] = &["pdf", "png", "jpg", "jpeg", "webp", "gif", "bmp", "txt"];

pub struct MediaManager;

impl MediaManager {
    fn has_allowed_extension(path: &Path, allowed: &[&str]) -> bool {
        let logical = Self::logical_path_for(path);
        logical
            .extension()
            .and_then(|e| e.to_str())
            .is_some_and(|ext| {
                let lower = ext.to_ascii_lowercase();
                allowed.contains(&lower.as_str())
            })
    }

    pub fn is_allowed_open_extension(path: &Path) -> bool {
        Self::has_allowed_extension(path, DOCUMENT_ALLOWED_EXTENSIONS)
    }

    /// Returns the encrypted sibling path (`<name>.avenc`) if not already suffixed.
    pub fn encrypted_path_for(path: &Path) -> PathBuf {
        let s = path.to_string_lossy();
        if s.ends_with(".avenc") {
            path.to_path_buf()
        } else {
            PathBuf::from(format!("{}.{}", s, ENCRYPTED_EXT))
        }
    }

    /// Strips a trailing `.avenc` suffix to recover the underlying logical filename/extension.
    pub fn logical_path_for(path: &Path) -> PathBuf {
        let s = path.to_string_lossy();
        if let Some(stripped) = s.strip_suffix(".avenc") {
            PathBuf::from(stripped)
        } else {
            path.to_path_buf()
        }
    }

    fn write_encrypted_file(
        vault: &VaultCrypto,
        target: &Path,
        plaintext: &[u8],
    ) -> Result<(), String> {
        let encrypted = vault.encrypt_bytes(plaintext)?;
        if let Some(parent) = target.parent() {
            fs::create_dir_all(parent).map_err(|e| e.to_string())?;
        }
        fs::write(target, encrypted).map_err(|e| format!("Failed writing encrypted media: {}", e))?;
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let _ = fs::set_permissions(target, fs::Permissions::from_mode(0o600));
        }
        Ok(())
    }

    pub fn save_photo_bytes_in_dir(
        vault: &VaultCrypto,
        photos_dir: &Path,
        plaintext: &[u8],
        filename: &str,
    ) -> Result<String, String> {
        let safe_name = AppPaths::sanitize_filename(filename)?;
        if !Self::has_allowed_extension(Path::new(&safe_name), PHOTO_ALLOWED_EXTENSIONS) {
            return Err("Unsupported or disallowed photo file extension".to_string());
        }
        let logical_path = photos_dir.join(&safe_name);
        let enc_path = Self::encrypted_path_for(&logical_path);

        Self::write_encrypted_file(vault, &enc_path, plaintext)?;

        if let Ok(img) = image::load_from_memory(plaintext) {
            let thumb = img.thumbnail(200, 200);
            let mut thumb_buf = std::io::Cursor::new(Vec::new());
            if thumb
                .write_to(&mut thumb_buf, image::ImageFormat::Png)
                .is_ok()
            {
                let thumb_logical = photos_dir.join(format!("thumb_{}", safe_name));
                let thumb_enc = Self::encrypted_path_for(&thumb_logical);
                let _ = Self::write_encrypted_file(vault, &thumb_enc, &thumb_buf.into_inner());
            }
        }

        Ok(logical_path.to_string_lossy().to_string())
    }

    /// Saves a photo from raw bytes into `photos/<safe_name>.avenc` and generates an encrypted thumbnail.
    /// Returns the logical path (`.../photos/<safe_name>`) stored in vault records.
    pub fn save_photo_bytes(
        vault: &VaultCrypto,
        plaintext: &[u8],
        filename: &str,
    ) -> Result<String, String> {
        Self::save_photo_bytes_in_dir(vault, &AppPaths::get_photos_dir(), plaintext, filename)
    }

    /// Saves a base64-encoded photo encrypted at rest.
    pub fn save_base64_photo(
        vault: &VaultCrypto,
        base64_data: &str,
        filename: &str,
    ) -> Result<String, String> {
        let clean = if let Some(idx) = base64_data.find(',') {
            &base64_data[idx + 1..]
        } else {
            base64_data
        };

        let decoded = base64::Engine::decode(&base64::engine::general_purpose::STANDARD, clean.trim())
            .map_err(|e| format!("Base64 decode error: {}", e))?;

        Self::save_photo_bytes(vault, &decoded, filename)
    }

    pub fn save_document_bytes_in_dir(
        vault: &VaultCrypto,
        docs_dir: &Path,
        plaintext: &[u8],
        filename: &str,
    ) -> Result<String, String> {
        let safe_name = AppPaths::sanitize_filename(filename)?;
        if !Self::has_allowed_extension(Path::new(&safe_name), DOCUMENT_ALLOWED_EXTENSIONS) {
            return Err("Unsupported or disallowed document file extension".to_string());
        }
        let logical_path = docs_dir.join(&safe_name);
        let enc_path = Self::encrypted_path_for(&logical_path);
        Self::write_encrypted_file(vault, &enc_path, plaintext)?;
        Ok(logical_path.to_string_lossy().to_string())
    }

    /// Saves a document from raw bytes encrypted at rest into `documents/<safe_name>.avenc`.
    pub fn save_document_bytes(
        vault: &VaultCrypto,
        plaintext: &[u8],
        filename: &str,
    ) -> Result<String, String> {
        Self::save_document_bytes_in_dir(vault, &AppPaths::get_documents_dir(), plaintext, filename)
    }

    /// Saves a base64-encoded document encrypted at rest.
    pub fn save_base64_document(
        vault: &VaultCrypto,
        base64_data: &str,
        filename: &str,
    ) -> Result<String, String> {
        let clean = if let Some(idx) = base64_data.find(',') {
            &base64_data[idx + 1..]
        } else {
            base64_data
        };
        let decoded = base64::Engine::decode(&base64::engine::general_purpose::STANDARD, clean.trim())
            .map_err(|e| format!("Base64 decode error: {}", e))?;

        Self::save_document_bytes(vault, &decoded, filename)
    }

    pub fn read_media_bytes_in_dirs(
        vault: &VaultCrypto,
        raw_path: &Path,
        photos_dir: &Path,
        docs_dir: &Path,
    ) -> Result<(Vec<u8>, PathBuf), String> {
        let resolved = Self::resolve_confined_media_file_in_dirs(raw_path, photos_dir, docs_dir)?;
        let bytes = fs::read(&resolved).map_err(|e| format!("Failed reading attachment: {}", e))?;
        let logical = Self::logical_path_for(&resolved);

        if resolved
            .extension()
            .and_then(|e| e.to_str())
            .is_some_and(|e| e.eq_ignore_ascii_case(ENCRYPTED_EXT))
            || bytes.starts_with(ATTACHMENT_MAGIC)
        {
            let plain = vault.decrypt_bytes(&bytes)?;
            Ok((plain, logical))
        } else {
            // Plaintext legacy attachment still inside the confined directory: return bytes
            // and transparently migrate it to encrypted form on disk.
            let enc_path = Self::encrypted_path_for(&resolved);
            if Self::write_encrypted_file(vault, &enc_path, &bytes).is_ok() {
                let _ = fs::remove_file(&resolved);
            }
            Ok((bytes, logical))
        }
    }

    /// Reads and decrypts a confined media/document file from `photos/` or `documents/`.
    pub fn read_media_bytes(
        vault: &VaultCrypto,
        raw_path: &Path,
    ) -> Result<(Vec<u8>, PathBuf), String> {
        Self::read_media_bytes_in_dirs(
            vault,
            raw_path,
            &AppPaths::get_photos_dir(),
            &AppPaths::get_documents_dir(),
        )
    }

    pub fn resolve_confined_media_file_in_dirs(
        requested: &Path,
        photos_dir: &Path,
        docs_dir: &Path,
    ) -> Result<PathBuf, String> {
        // Try direct path and `.avenc` sibling first.
        let mut candidates = vec![
            Self::encrypted_path_for(requested),
            requested.to_path_buf(),
        ];

        // Also match by basename inside photos/ or documents/ so moved vaults still resolve safely.
        if let Some(fname) = requested.file_name().and_then(|f| f.to_str()) {
            if let Ok(safe) = AppPaths::sanitize_filename(fname) {
                let logical_name = safe.strip_suffix(".avenc").unwrap_or(&safe);
                candidates.push(photos_dir.join(format!("{}.{}", logical_name, ENCRYPTED_EXT)));
                candidates.push(photos_dir.join(logical_name));
                candidates.push(docs_dir.join(format!("{}.{}", logical_name, ENCRYPTED_EXT)));
                candidates.push(docs_dir.join(logical_name));
            }
        }

        for cand in candidates {
            if cand.exists()
                && cand.is_file()
                && (AppPaths::is_path_within(&cand, photos_dir)
                    || AppPaths::is_path_within(&cand, docs_dir))
            {
                return Ok(cand);
            }
        }

        Err("Attachment not found or outside allowed vault directories".to_string())
    }

    /// Resolves a logical or encrypted media path, strictly verifying confinement to `photos/` or `documents/`.
    pub fn resolve_confined_media_file(requested: &Path) -> Result<PathBuf, String> {
        Self::resolve_confined_media_file_in_dirs(
            requested,
            &AppPaths::get_photos_dir(),
            &AppPaths::get_documents_dir(),
        )
    }

    pub fn encrypt_existing_plaintext_media_in_dirs(
        vault: &VaultCrypto,
        photos_dir: &Path,
        docs_dir: &Path,
    ) -> usize {
        let mut migrated = 0usize;
        for dir in [photos_dir, docs_dir] {
            let Ok(entries) = fs::read_dir(dir) else {
                continue;
            };
            for entry in entries.flatten() {
                let path = entry.path();
                if !path.is_file() {
                    continue;
                }
                let is_enc = path
                    .extension()
                    .and_then(|e| e.to_str())
                    .is_some_and(|e| e.eq_ignore_ascii_case(ENCRYPTED_EXT));
                if is_enc {
                    continue;
                }
                if let Ok(bytes) = fs::read(&path) {
                    if bytes.starts_with(ATTACHMENT_MAGIC) {
                        continue;
                    }
                    let enc_path = Self::encrypted_path_for(&path);
                    if Self::write_encrypted_file(vault, &enc_path, &bytes).is_ok() {
                        let _ = fs::remove_file(&path);
                        migrated += 1;
                    }
                }
            }
        }
        migrated
    }

    /// One-way encryption migration for any plaintext files in `photos/` and `documents/`.
    pub fn encrypt_existing_plaintext_media(vault: &VaultCrypto) -> usize {
        Self::encrypt_existing_plaintext_media_in_dirs(
            vault,
            &AppPaths::get_photos_dir(),
            &AppPaths::get_documents_dir(),
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tiny_png_bytes() -> Vec<u8> {
        let img = image::RgbaImage::from_pixel(4, 4, image::Rgba([59, 110, 165, 255]));
        let mut buf = std::io::Cursor::new(Vec::new());
        img.write_to(&mut buf, image::ImageFormat::Png).unwrap();
        buf.into_inner()
    }

    #[test]
    fn test_encrypted_photo_thumbnail_document_and_confinement() {
        let base = std::env::temp_dir().join(format!("av_media_test_{}", rand::random::<u64>()));
        let photos_dir = base.join("photos");
        let docs_dir = base.join("documents");
        let vault_path = base.join("armoryvault.v4.enc");
        fs::create_dir_all(&photos_dir).unwrap();
        fs::create_dir_all(&docs_dir).unwrap();

        let mut vault = VaultCrypto::new(vault_path);
        vault.setup_vault("MediaVaultPass99!", "{}").unwrap();

        // Save PNG photo -> creates encrypted .avenc photo + encrypted PNG thumbnail.
        let png = tiny_png_bytes();
        let saved_photo =
            MediaManager::save_photo_bytes_in_dir(&vault, &photos_dir, &png, "rifle_01.png")
                .unwrap();
        let enc_photo = photos_dir.join("rifle_01.png.avenc");
        let enc_thumb = photos_dir.join("thumb_rifle_01.png.avenc");
        assert!(enc_photo.exists());
        assert!(enc_thumb.exists());
        assert!(fs::read(&enc_photo).unwrap().starts_with(ATTACHMENT_MAGIC));
        assert!(fs::read(&enc_thumb).unwrap().starts_with(ATTACHMENT_MAGIC));

        let (decrypted_photo, logical_photo) = MediaManager::read_media_bytes_in_dirs(
            &vault,
            Path::new(&saved_photo),
            &photos_dir,
            &docs_dir,
        )
        .unwrap();
        assert_eq!(decrypted_photo, png);
        assert_eq!(logical_photo.file_name().unwrap(), "rifle_01.png");

        // Save document -> encrypted on disk, decrypted identically.
        let pdf_bytes = b"%PDF-1.7\nMock Form 4 Tax Stamp\n%%EOF";
        let saved_doc =
            MediaManager::save_document_bytes_in_dir(&vault, &docs_dir, pdf_bytes, "form4.pdf")
                .unwrap();
        let enc_doc = docs_dir.join("form4.pdf.avenc");
        assert!(enc_doc.exists());
        assert_ne!(fs::read(&enc_doc).unwrap(), pdf_bytes);
        let (decrypted_doc, _) = MediaManager::read_media_bytes_in_dirs(
            &vault,
            Path::new(&saved_doc),
            &photos_dir,
            &docs_dir,
        )
        .unwrap();
        assert_eq!(decrypted_doc, pdf_bytes);

        // Path traversal on save must fail.
        assert!(MediaManager::save_photo_bytes_in_dir(
            &vault,
            &photos_dir,
            &png,
            "../../escape.png"
        )
        .is_err());

        // Reading a file outside photos/documents must be rejected.
        let outside = base.join("host_secret.txt");
        fs::write(&outside, b"do-not-leak").unwrap();
        assert!(
            MediaManager::read_media_bytes_in_dirs(&vault, &outside, &photos_dir, &docs_dir)
                .is_err()
        );

        // Plaintext legacy attachment in documents/ gets transparently encrypted.
        let legacy_doc = docs_dir.join("legacy_receipt.txt");
        fs::write(&legacy_doc, b"legacy receipt text").unwrap();
        let migrated =
            MediaManager::encrypt_existing_plaintext_media_in_dirs(&vault, &photos_dir, &docs_dir);
        assert_eq!(migrated, 1);
        assert!(!legacy_doc.exists());
        assert!(docs_dir.join("legacy_receipt.txt.avenc").exists());

        // Locked vault must refuse to decrypt attachments.
        vault.lock();
        assert!(MediaManager::read_media_bytes_in_dirs(
            &vault,
            Path::new(&saved_doc),
            &photos_dir,
            &docs_dir
        )
        .is_err());

        let _ = fs::remove_dir_all(&base);
    }

    #[test]
    fn test_media_extension_allowlists_reject_unsafe_extensions() {
        let base = std::env::temp_dir().join(format!("av_media_ext_test_{}", rand::random::<u64>()));
        let photos_dir = base.join("photos");
        let docs_dir = base.join("documents");
        let vault_path = base.join("armoryvault.v4.enc");
        fs::create_dir_all(&photos_dir).unwrap();
        fs::create_dir_all(&docs_dir).unwrap();

        let mut vault = VaultCrypto::new(vault_path);
        vault.setup_vault("MediaExtPass99!", "{}").unwrap();

        assert!(MediaManager::save_photo_bytes_in_dir(&vault, &photos_dir, b"<svg/>", "xss.svg").is_err());
        assert!(MediaManager::save_photo_bytes_in_dir(&vault, &photos_dir, b"<html/>", "page.html").is_err());
        assert!(MediaManager::save_document_bytes_in_dir(&vault, &docs_dir, b"MZ", "payload.exe").is_err());
        assert!(MediaManager::save_document_bytes_in_dir(&vault, &docs_dir, b"#!/bin/sh", "run.sh").is_err());

        assert!(MediaManager::is_allowed_open_extension(Path::new("/vault/documents/stamp.pdf")));
        assert!(MediaManager::is_allowed_open_extension(Path::new("/vault/photos/rifle.jpg")));
        assert!(MediaManager::is_allowed_open_extension(Path::new("/vault/documents/notes.txt")));
        assert!(!MediaManager::is_allowed_open_extension(Path::new("/vault/documents/evil.exe")));
        assert!(!MediaManager::is_allowed_open_extension(Path::new("/vault/documents/script.sh")));
        assert!(!MediaManager::is_allowed_open_extension(Path::new("/vault/documents/noext")));

        let _ = fs::remove_dir_all(&base);
    }
}
