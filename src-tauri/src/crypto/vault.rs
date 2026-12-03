use aes_gcm::{
    aead::{Aead, KeyInit},
    Aes256Gcm, Nonce,
};
use argon2::{Algorithm, Argon2, Params, Version};
use rand::Rng;
use serde::{Deserialize, Serialize};
use std::fs;
use std::path::{Path, PathBuf};
use zeroize::{Zeroize, Zeroizing};

const KEY_LEN: usize = 32;
const LEGACY_PBKDF2_ROUNDS: u32 = 100_000;

// OWASP Argon2id defaults: 64 MiB memory, 3 iterations, 1 lane.
const DEFAULT_ARGON2_MEMORY_KIB: u32 = 65_536;
const DEFAULT_ARGON2_ITERATIONS: u32 = 3;
const DEFAULT_ARGON2_PARALLELISM: u32 = 1;

pub const ATTACHMENT_MAGIC: &[u8; 4] = b"AV4F";

#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct KdfParams {
    pub algorithm: String,
    pub version: u32,
    pub memory_kib: u32,
    pub iterations: u32,
    pub parallelism: u32,
    pub salt: String,
}

#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct SealedBlob {
    pub iv: String,
    #[serde(rename = "authTag")]
    pub auth_tag: String,
    pub ciphertext: String,
}

#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct V4Header {
    pub format: String,
    pub version: u32,
    pub kdf: KdfParams,
    #[serde(rename = "passwordWrappedKey")]
    pub password_wrapped_key: SealedBlob,
    #[serde(rename = "recoveryWrappedKey")]
    pub recovery_wrapped_key: SealedBlob,
    #[serde(rename = "encryptedRecoveryKey")]
    pub encrypted_recovery_key: SealedBlob,
}

#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct EncryptedVaultV4 {
    pub format: String,
    pub version: u32,
    pub kdf: KdfParams,
    #[serde(rename = "passwordWrappedKey")]
    pub password_wrapped_key: SealedBlob,
    #[serde(rename = "recoveryWrappedKey")]
    pub recovery_wrapped_key: SealedBlob,
    #[serde(rename = "encryptedRecoveryKey")]
    pub encrypted_recovery_key: SealedBlob,
    pub data: SealedBlob,
}

// Legacy v2/v3 envelope structures for one-way migration import.
#[derive(Deserialize, Debug)]
struct LegacyVaultMeta {
    salt: String,
    iv: String,
    #[serde(rename = "authTag")]
    auth_tag: String,
    #[serde(rename = "encryptedMasterKey")]
    encrypted_master_key: String,
}

#[derive(Deserialize, Debug)]
struct LegacyEncryptedVaultFile {
    vault: LegacyVaultMeta,
    #[serde(rename = "dataIv")]
    data_iv: String,
    #[serde(rename = "dataAuthTag")]
    data_auth_tag: String,
    #[serde(rename = "encryptedData")]
    encrypted_data: String,
}

pub struct VaultCrypto {
    pub vault_path: PathBuf,
    master_key: Option<Zeroizing<[u8; KEY_LEN]>>,
    recovery_key: Option<Zeroizing<[u8; KEY_LEN]>>,
    header: Option<V4Header>,
    kdf_memory_kib: u32,
    kdf_iterations: u32,
    kdf_parallelism: u32,
}

impl Drop for VaultCrypto {
    fn drop(&mut self) {
        self.lock();
    }
}

impl VaultCrypto {
    pub fn new<P: AsRef<Path>>(vault_path: P) -> Self {
        Self {
            vault_path: vault_path.as_ref().to_path_buf(),
            master_key: None,
            recovery_key: None,
            header: None,
            kdf_memory_kib: DEFAULT_ARGON2_MEMORY_KIB,
            kdf_iterations: DEFAULT_ARGON2_ITERATIONS,
            kdf_parallelism: DEFAULT_ARGON2_PARALLELISM,
        }
    }

    #[cfg(test)]
    pub fn new_with_kdf<P: AsRef<Path>>(
        vault_path: P,
        memory_kib: u32,
        iterations: u32,
        parallelism: u32,
    ) -> Self {
        Self {
            vault_path: vault_path.as_ref().to_path_buf(),
            master_key: None,
            recovery_key: None,
            header: None,
            kdf_memory_kib: memory_kib,
            kdf_iterations: iterations,
            kdf_parallelism: parallelism,
        }
    }

    pub fn is_vault_setup(&self) -> bool {
        self.vault_path.exists()
    }

    pub fn is_locked(&self) -> bool {
        self.master_key.is_none()
    }

    pub fn lock(&mut self) {
        self.master_key = None;
        self.recovery_key = None;
        self.header = None;
    }

    pub fn get_recovery_code(&self) -> Option<String> {
        self.recovery_key.as_ref().map(|rk| hex::encode(rk.as_ref()))
    }

    pub fn is_v4_file(path: &Path) -> bool {
        let Ok(raw) = fs::read_to_string(path) else {
            return false;
        };
        let Ok(val) = serde_json::from_str::<serde_json::Value>(&raw) else {
            return false;
        };
        val.get("format").and_then(|v| v.as_str()) == Some("armoryvault_v4")
            && val.get("version").and_then(|v| v.as_u64()) == Some(4)
    }

    pub fn is_legacy_v2_v3_file(path: &Path) -> bool {
        let Ok(raw) = fs::read_to_string(path) else {
            return false;
        };
        serde_json::from_str::<LegacyEncryptedVaultFile>(&raw).is_ok()
    }

    fn validate_kdf_params(kdf: &KdfParams) -> Result<(), String> {
        if kdf.algorithm != "argon2id" {
            return Err(format!("Unsupported KDF algorithm: {}", kdf.algorithm));
        }
        if !(1..=1_048_576).contains(&kdf.memory_kib) {
            return Err("Argon2id memory parameter out of safe bounds".to_string());
        }
        if !(1..=64).contains(&kdf.iterations) {
            return Err("Argon2id iterations parameter out of safe bounds".to_string());
        }
        if !(1..=16).contains(&kdf.parallelism) {
            return Err("Argon2id parallelism parameter out of safe bounds".to_string());
        }
        Ok(())
    }

    fn derive_argon2id_key(
        password: &str,
        salt: &[u8],
        memory_kib: u32,
        iterations: u32,
        parallelism: u32,
    ) -> Result<Zeroizing<[u8; KEY_LEN]>, String> {
        let params = Params::new(memory_kib, iterations, parallelism, Some(KEY_LEN))
            .map_err(|e| format!("Invalid Argon2id parameters: {}", e))?;
        let argon2 = Argon2::new(Algorithm::Argon2id, Version::V0x13, params);
        let mut out = Zeroizing::new([0u8; KEY_LEN]);
        argon2
            .hash_password_into(password.as_bytes(), salt, out.as_mut())
            .map_err(|e| format!("Argon2id derivation failed: {}", e))?;
        Ok(out)
    }

    fn seal_blob(key: &[u8; KEY_LEN], plaintext: &[u8]) -> Result<SealedBlob, String> {
        let mut rng = rand::rng();
        let mut iv = [0u8; 12];
        rng.fill_bytes(&mut iv);

        let cipher = Aes256Gcm::new_from_slice(key)
            .map_err(|e| format!("Cipher initialization error: {}", e))?;
        let nonce = Nonce::from(iv);
        let mut combined = cipher
            .encrypt(&nonce, plaintext)
            .map_err(|e| format!("Encryption error: {}", e))?;
        if combined.len() < 16 {
            return Err("Invalid ciphertext length".to_string());
        }
        let split_at = combined.len() - 16;
        let auth_tag = combined.split_off(split_at);
        Ok(SealedBlob {
            iv: hex::encode(iv),
            auth_tag: hex::encode(auth_tag),
            ciphertext: hex::encode(combined),
        })
    }

    fn open_blob(key: &[u8; KEY_LEN], blob: &SealedBlob) -> Result<Zeroizing<Vec<u8>>, String> {
        let iv = hex::decode(&blob.iv).map_err(|e| format!("Invalid IV: {}", e))?;
        let auth_tag =
            hex::decode(&blob.auth_tag).map_err(|e| format!("Invalid auth tag: {}", e))?;
        let mut combined =
            hex::decode(&blob.ciphertext).map_err(|e| format!("Invalid ciphertext: {}", e))?;
        combined.extend_from_slice(&auth_tag);

        let cipher = Aes256Gcm::new_from_slice(key)
            .map_err(|e| format!("Cipher initialization error: {}", e))?;
        let nonce = Nonce::try_from(iv.as_slice()).map_err(|_| "Invalid nonce length".to_string())?;
        let plaintext = cipher
            .decrypt(&nonce, combined.as_ref())
            .map_err(|_| "Authentication failed".to_string())?;
        Ok(Zeroizing::new(plaintext))
    }

    fn write_atomic(path: &Path, content: &str) -> Result<(), String> {
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent).map_err(|e| e.to_string())?;
        }
        let tmp_name = format!(
            "{}.tmp.{}",
            path.file_name()
                .and_then(|n| n.to_str())
                .unwrap_or("vault"),
            rand::random::<u32>()
        );
        let tmp_path = path.with_file_name(tmp_name);
        fs::write(&tmp_path, content).map_err(|e| format!("Failed writing temp vault: {}", e))?;
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let _ = fs::set_permissions(&tmp_path, fs::Permissions::from_mode(0o600));
        }
        fs::rename(&tmp_path, path).map_err(|e| {
            let _ = fs::remove_file(&tmp_path);
            format!("Failed committing vault file: {}", e)
        })?;
        Ok(())
    }

    /// Initializes a new v4 vault with Argon2id + AES-256-GCM and returns the 64-char hex recovery key.
    pub fn setup_vault(&mut self, password: &str, initial_json: &str) -> Result<String, String> {
        if self.vault_path.exists() {
            return Err("Vault is already initialized".to_string());
        }
        if password.len() < 8 {
            return Err("Master password must be at least 8 characters long".to_string());
        }

        let mut rng = rand::rng();
        let mut master_key = Zeroizing::new([0u8; KEY_LEN]);
        rng.fill_bytes(master_key.as_mut());

        let mut recovery_key = Zeroizing::new([0u8; KEY_LEN]);
        rng.fill_bytes(recovery_key.as_mut());

        let mut salt = [0u8; 16];
        rng.fill_bytes(&mut salt);

        let kek = Self::derive_argon2id_key(
            password,
            &salt,
            self.kdf_memory_kib,
            self.kdf_iterations,
            self.kdf_parallelism,
        )?;

        let password_wrapped_key = Self::seal_blob(&kek, master_key.as_ref())?;
        let recovery_wrapped_key = Self::seal_blob(&recovery_key, master_key.as_ref())?;
        let encrypted_recovery_key = Self::seal_blob(&master_key, recovery_key.as_ref())?;
        let data = Self::seal_blob(&master_key, initial_json.as_bytes())?;

        let kdf = KdfParams {
            algorithm: "argon2id".to_string(),
            version: 19,
            memory_kib: self.kdf_memory_kib,
            iterations: self.kdf_iterations,
            parallelism: self.kdf_parallelism,
            salt: hex::encode(salt),
        };

        let header = V4Header {
            format: "armoryvault_v4".to_string(),
            version: 4,
            kdf: kdf.clone(),
            password_wrapped_key: password_wrapped_key.clone(),
            recovery_wrapped_key: recovery_wrapped_key.clone(),
            encrypted_recovery_key: encrypted_recovery_key.clone(),
        };

        let file = EncryptedVaultV4 {
            format: header.format.clone(),
            version: header.version,
            kdf,
            password_wrapped_key,
            recovery_wrapped_key,
            encrypted_recovery_key,
            data,
        };

        let serialized = serde_json::to_string_pretty(&file)
            .map_err(|e| format!("Failed serializing v4 vault: {}", e))?;
        Self::write_atomic(&self.vault_path, &serialized)?;

        let recovery_hex = hex::encode(recovery_key.as_ref());
        self.master_key = Some(master_key);
        self.recovery_key = Some(recovery_key);
        self.header = Some(header);
        Ok(recovery_hex)
    }

    /// Unlocks a v4 vault with the master password and returns the decrypted JSON string.
    pub fn unlock_vault(&mut self, password: &str) -> Result<String, String> {
        let file = self.read_v4_file()?;
        Self::validate_kdf_params(&file.kdf)?;
        let salt = hex::decode(&file.kdf.salt).map_err(|e| format!("Invalid KDF salt: {}", e))?;
        let kek = Self::derive_argon2id_key(
            password,
            &salt,
            file.kdf.memory_kib,
            file.kdf.iterations,
            file.kdf.parallelism,
        )?;

        let mk_vec = Self::open_blob(&kek, &file.password_wrapped_key)
            .map_err(|_| "Incorrect master password".to_string())?;
        self.finish_unlock(file, mk_vec)
    }

    /// Unlocks a v4 vault using the 64-character hex recovery key.
    pub fn unlock_with_recovery_code(&mut self, code: &str) -> Result<String, String> {
        let file = self.read_v4_file()?;
        let clean: String = code.chars().filter(|c| !c.is_whitespace() && *c != '-').collect();
        let rk_bytes = hex::decode(&clean).map_err(|_| "Invalid recovery key format".to_string())?;
        if rk_bytes.len() != KEY_LEN {
            return Err("Recovery key must be 64 hexadecimal characters".to_string());
        }
        let mut rk = Zeroizing::new([0u8; KEY_LEN]);
        rk.copy_from_slice(&rk_bytes);

        let mk_vec = Self::open_blob(&rk, &file.recovery_wrapped_key)
            .map_err(|_| "Invalid recovery key".to_string())?;
        self.finish_unlock(file, mk_vec)
    }

    fn finish_unlock(
        &mut self,
        file: EncryptedVaultV4,
        mk_vec: Zeroizing<Vec<u8>>,
    ) -> Result<String, String> {
        if mk_vec.len() != KEY_LEN {
            return Err("Invalid decrypted master key length".to_string());
        }
        let mut master_key = Zeroizing::new([0u8; KEY_LEN]);
        master_key.copy_from_slice(mk_vec.as_slice());

        let rk_vec = Self::open_blob(&master_key, &file.encrypted_recovery_key)
            .map_err(|_| "Corrupted recovery key metadata".to_string())?;
        if rk_vec.len() != KEY_LEN {
            return Err("Invalid recovery key metadata length".to_string());
        }
        let mut recovery_key = Zeroizing::new([0u8; KEY_LEN]);
        recovery_key.copy_from_slice(rk_vec.as_slice());

        let data_bytes = Self::open_blob(&master_key, &file.data)
            .map_err(|_| "Vault payload authentication failed".to_string())?;
        let json_str = String::from_utf8(data_bytes.to_vec())
            .map_err(|e| format!("Vault payload is not valid UTF-8: {}", e))?;

        self.header = Some(V4Header {
            format: file.format,
            version: file.version,
            kdf: file.kdf,
            password_wrapped_key: file.password_wrapped_key,
            recovery_wrapped_key: file.recovery_wrapped_key,
            encrypted_recovery_key: file.encrypted_recovery_key,
        });
        self.master_key = Some(master_key);
        self.recovery_key = Some(recovery_key);

        Ok(json_str)
    }

    fn read_v4_file(&self) -> Result<EncryptedVaultV4, String> {
        if !self.vault_path.exists() {
            return Err("Vault file does not exist".to_string());
        }
        let raw = fs::read_to_string(&self.vault_path).map_err(|e| e.to_string())?;
        let parsed: EncryptedVaultV4 =
            serde_json::from_str(&raw).map_err(|e| format!("Invalid v4 vault file: {}", e))?;
        if parsed.format != "armoryvault_v4" || parsed.version != 4 {
            return Err("Unsupported vault format version".to_string());
        }
        Ok(parsed)
    }

    /// Decrypts the current vault file on disk using the active in-memory master key
    /// and synchronizes the cached header and recovery key with disk.
    pub fn decrypt_vault(&mut self) -> Result<String, String> {
        let master_key = self
            .master_key
            .as_ref()
            .ok_or_else(|| "Vault is locked".to_string())?;
        let file = self.read_v4_file()?;
        Self::validate_kdf_params(&file.kdf)?;
        let rk_vec = Self::open_blob(master_key, &file.encrypted_recovery_key)
            .map_err(|_| "Corrupted recovery key metadata".to_string())?;
        if rk_vec.len() != KEY_LEN {
            return Err("Invalid recovery key metadata length".to_string());
        }
        let mut recovery_key = Zeroizing::new([0u8; KEY_LEN]);
        recovery_key.copy_from_slice(rk_vec.as_slice());

        let data_bytes = Self::open_blob(master_key, &file.data)
            .map_err(|_| "Vault cannot be decrypted with current session key".to_string())?;
        let json_str = String::from_utf8(data_bytes.to_vec())
            .map_err(|e| format!("Vault payload is not valid UTF-8: {}", e))?;

        self.header = Some(V4Header {
            format: file.format,
            version: file.version,
            kdf: file.kdf,
            password_wrapped_key: file.password_wrapped_key,
            recovery_wrapped_key: file.recovery_wrapped_key,
            encrypted_recovery_key: file.encrypted_recovery_key,
        });
        self.recovery_key = Some(recovery_key);

        Ok(json_str)
    }

    /// Encrypts and atomically persists the unified vault JSON payload.
    pub fn encrypt_vault(&self, json_str: &str) -> Result<(), String> {
        let master_key = self
            .master_key
            .as_ref()
            .ok_or_else(|| "Vault is locked".to_string())?;
        let header = self
            .header
            .as_ref()
            .ok_or_else(|| "Vault header unavailable".to_string())?;

        let data = Self::seal_blob(master_key, json_str.as_bytes())?;
        let file = EncryptedVaultV4 {
            format: header.format.clone(),
            version: header.version,
            kdf: header.kdf.clone(),
            password_wrapped_key: header.password_wrapped_key.clone(),
            recovery_wrapped_key: header.recovery_wrapped_key.clone(),
            encrypted_recovery_key: header.encrypted_recovery_key.clone(),
            data,
        };
        let serialized = serde_json::to_string_pretty(&file)
            .map_err(|e| format!("Serialization error: {}", e))?;
        Self::write_atomic(&self.vault_path, &serialized)
    }

    /// Changes the master password and optionally rotates the recovery key without invalidating attachments.
    pub fn change_password(
        &mut self,
        current_password: &str,
        new_password: &str,
        regenerate_recovery_key: bool,
    ) -> Result<Option<String>, String> {
        if new_password.len() < 8 {
            return Err("New password must be at least 8 characters long".to_string());
        }

        // Verify current password against on-disk header.
        let file = self.read_v4_file()?;
        Self::validate_kdf_params(&file.kdf)?;
        let old_salt = hex::decode(&file.kdf.salt).map_err(|e| e.to_string())?;
        let old_kek = Self::derive_argon2id_key(
            current_password,
            &old_salt,
            file.kdf.memory_kib,
            file.kdf.iterations,
            file.kdf.parallelism,
        )?;
        let mk_vec = Self::open_blob(&old_kek, &file.password_wrapped_key)
            .map_err(|_| "Current master password is incorrect".to_string())?;
        if mk_vec.len() != KEY_LEN {
            return Err("Invalid master key length".to_string());
        }
        let mut master_key = Zeroizing::new([0u8; KEY_LEN]);
        master_key.copy_from_slice(mk_vec.as_slice());

        // Derive new KEK with fresh salt.
        let mut rng = rand::rng();
        let mut new_salt = [0u8; 16];
        rng.fill_bytes(&mut new_salt);
        let new_kek = Self::derive_argon2id_key(
            new_password,
            &new_salt,
            self.kdf_memory_kib,
            self.kdf_iterations,
            self.kdf_parallelism,
        )?;

        let new_pw_wrapped = Self::seal_blob(&new_kek, master_key.as_ref())?;
        let (new_rk, new_rk_wrapped, new_enc_rk, returned_code) = if regenerate_recovery_key {
            let mut rk = Zeroizing::new([0u8; KEY_LEN]);
            rng.fill_bytes(rk.as_mut());
            let wrapped = Self::seal_blob(&rk, master_key.as_ref())?;
            let stored = Self::seal_blob(&master_key, rk.as_ref())?;
            let hex_code = hex::encode(rk.as_ref());
            (rk, wrapped, stored, Some(hex_code))
        } else {
            let rk_vec = Self::open_blob(&master_key, &file.encrypted_recovery_key)?;
            if rk_vec.len() != KEY_LEN {
                return Err("Invalid decrypted recovery key length".to_string());
            }
            let mut rk = Zeroizing::new([0u8; KEY_LEN]);
            rk.copy_from_slice(rk_vec.as_slice());
            (
                rk,
                file.recovery_wrapped_key.clone(),
                file.encrypted_recovery_key.clone(),
                None,
            )
        };

        let new_kdf = KdfParams {
            algorithm: "argon2id".to_string(),
            version: 19,
            memory_kib: self.kdf_memory_kib,
            iterations: self.kdf_iterations,
            parallelism: self.kdf_parallelism,
            salt: hex::encode(new_salt),
        };

        let updated_file = EncryptedVaultV4 {
            format: "armoryvault_v4".to_string(),
            version: 4,
            kdf: new_kdf.clone(),
            password_wrapped_key: new_pw_wrapped.clone(),
            recovery_wrapped_key: new_rk_wrapped.clone(),
            encrypted_recovery_key: new_enc_rk.clone(),
            data: file.data,
        };

        let serialized = serde_json::to_string_pretty(&updated_file)
            .map_err(|e| format!("Serialization error: {}", e))?;
        Self::write_atomic(&self.vault_path, &serialized)?;

        self.header = Some(V4Header {
            format: "armoryvault_v4".to_string(),
            version: 4,
            kdf: new_kdf,
            password_wrapped_key: new_pw_wrapped,
            recovery_wrapped_key: new_rk_wrapped,
            encrypted_recovery_key: new_enc_rk,
        });
        self.master_key = Some(master_key);
        self.recovery_key = Some(new_rk);

        Ok(returned_code)
    }

    /// Rotates the recovery key after verifying the current master password.
    pub fn regenerate_recovery_key(&mut self, current_password: &str) -> Result<String, String> {
        let code = self.change_password(current_password, current_password, true)?;
        code.ok_or_else(|| "Failed to regenerate recovery key".to_string())
    }

    /// Encrypts binary attachment bytes (photo, thumbnail, PDF) using the active master key.
    /// Layout: `AV4F` (4 bytes) || 12-byte random nonce || AES-256-GCM ciphertext + 16-byte tag.
    pub fn encrypt_bytes(&self, plaintext: &[u8]) -> Result<Vec<u8>, String> {
        let master_key = self
            .master_key
            .as_ref()
            .ok_or_else(|| "Vault is locked".to_string())?;
        let mut rng = rand::rng();
        let mut iv = [0u8; 12];
        rng.fill_bytes(&mut iv);

        let cipher = Aes256Gcm::new_from_slice(master_key.as_ref())
            .map_err(|e| format!("Cipher init error: {}", e))?;
        let nonce = Nonce::from(iv);
        let ciphertext = cipher
            .encrypt(&nonce, plaintext)
            .map_err(|e| format!("Attachment encryption error: {}", e))?;

        let mut out = Vec::with_capacity(4 + 12 + ciphertext.len());
        out.extend_from_slice(ATTACHMENT_MAGIC);
        out.extend_from_slice(&iv);
        out.extend_from_slice(&ciphertext);
        Ok(out)
    }

    /// Decrypts binary attachment bytes previously created by `encrypt_bytes`.
    pub fn decrypt_bytes(&self, blob: &[u8]) -> Result<Vec<u8>, String> {
        let master_key = self
            .master_key
            .as_ref()
            .ok_or_else(|| "Vault is locked".to_string())?;
        if blob.len() < 4 + 12 + 16 || &blob[..4] != ATTACHMENT_MAGIC {
            return Err("Invalid encrypted attachment header".to_string());
        }
        let nonce = Nonce::try_from(&blob[4..16])
            .map_err(|_| "Invalid attachment nonce".to_string())?;
        let cipher = Aes256Gcm::new_from_slice(master_key.as_ref())
            .map_err(|e| format!("Cipher init error: {}", e))?;
        cipher
            .decrypt(&nonce, &blob[16..])
            .map_err(|_| "Attachment authentication failed".to_string())
    }

    /// One-way decryptor for legacy v2/v3 `.enc` vaults (PBKDF2-HMAC-SHA256 100k + AES-256-GCM).
    /// Returns the decrypted JSON payload and the legacy master key (for optional sidecar decryption).
    pub fn decrypt_legacy_v2_v3_file(
        path: &Path,
        secret: &str,
        use_recovery_code: bool,
    ) -> Result<(String, Zeroizing<[u8; KEY_LEN]>), String> {
        let raw = fs::read_to_string(path).map_err(|e| format!("Failed reading legacy file: {}", e))?;
        let parsed: LegacyEncryptedVaultFile = serde_json::from_str(&raw)
            .map_err(|e| format!("File is not a valid legacy v2/v3 vault: {}", e))?;

        let mut legacy_mk = Zeroizing::new([0u8; KEY_LEN]);
        if use_recovery_code {
            let clean: String = secret
                .chars()
                .filter(|c| !c.is_whitespace() && *c != '-')
                .collect();
            let decoded = hex::decode(&clean)
                .map_err(|_| "Invalid legacy recovery code format".to_string())?;
            if decoded.len() != KEY_LEN {
                return Err("Legacy recovery code must be 64 hexadecimal characters".to_string());
            }
            legacy_mk.copy_from_slice(&decoded);
        } else {
            let salt = hex::decode(&parsed.vault.salt).map_err(|e| e.to_string())?;
            let iv = hex::decode(&parsed.vault.iv).map_err(|e| e.to_string())?;
            let tag = hex::decode(&parsed.vault.auth_tag).map_err(|e| e.to_string())?;
            let mut combined =
                hex::decode(&parsed.vault.encrypted_master_key).map_err(|e| e.to_string())?;
            combined.extend_from_slice(&tag);

            let mut derived = Zeroizing::new([0u8; KEY_LEN]);
            pbkdf2::pbkdf2_hmac::<sha2::Sha256>(
                secret.as_bytes(),
                &salt,
                LEGACY_PBKDF2_ROUNDS,
                derived.as_mut(),
            );

            let cipher = Aes256Gcm::new_from_slice(derived.as_ref()).map_err(|e| e.to_string())?;
            let nonce = Nonce::try_from(iv.as_slice()).map_err(|_| "Invalid legacy IV".to_string())?;
            let mut mk_vec = cipher
                .decrypt(&nonce, combined.as_ref())
                .map_err(|_| "Incorrect legacy vault password".to_string())?;
            if mk_vec.len() != KEY_LEN {
                mk_vec.zeroize();
                return Err("Invalid legacy master key length".to_string());
            }
            legacy_mk.copy_from_slice(&mk_vec);
            mk_vec.zeroize();
        }

        let json = Self::decrypt_legacy_payload(&parsed, &legacy_mk)?;
        Ok((json, legacy_mk))
    }

    /// Decrypts legacy v2/v3 sidecar files (`activity_log.enc`, `skus_database.enc`) using the legacy master key.
    pub fn decrypt_legacy_sidecar(
        path: &Path,
        legacy_mk: &[u8; KEY_LEN],
    ) -> Result<Option<String>, String> {
        if !path.exists() {
            return Ok(None);
        }
        let raw = fs::read_to_string(path).map_err(|e| e.to_string())?;
        let parsed: LegacyEncryptedVaultFile = match serde_json::from_str(&raw) {
            Ok(p) => p,
            Err(_) => return Ok(None),
        };
        Self::decrypt_legacy_payload(&parsed, legacy_mk).map(Some)
    }

    fn decrypt_legacy_payload(
        file: &LegacyEncryptedVaultFile,
        master_key: &[u8; KEY_LEN],
    ) -> Result<String, String> {
        let iv = hex::decode(&file.data_iv).map_err(|e| e.to_string())?;
        let tag = hex::decode(&file.data_auth_tag).map_err(|e| e.to_string())?;
        let mut combined = hex::decode(&file.encrypted_data).map_err(|e| e.to_string())?;
        combined.extend_from_slice(&tag);

        let cipher = Aes256Gcm::new_from_slice(master_key).map_err(|e| e.to_string())?;
        let nonce = Nonce::try_from(iv.as_slice()).map_err(|_| "Invalid legacy data IV".to_string())?;
        let plaintext = cipher
            .decrypt(&nonce, combined.as_ref())
            .map_err(|_| "Failed to decrypt legacy vault payload".to_string())?;
        String::from_utf8(plaintext).map_err(|e| format!("Legacy vault UTF-8 error: {}", e))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn test_vault_path(label: &str) -> PathBuf {
        std::env::temp_dir().join(format!(
            "armoryvault_v4_test_{}_{}.enc",
            label,
            rand::random::<u64>()
        ))
    }

    #[test]
    fn test_v4_setup_unlock_recovery_and_lock() {
        let path = test_vault_path("lifecycle");
        let mut vc = VaultCrypto::new_with_kdf(&path, 8192, 1, 1);
        assert!(!vc.is_vault_setup());
        assert!(vc.is_locked());

        let initial = r#"{"schemaVersion":4,"firearms":[{"id":1,"make":"CZ","model":"75"}]}"#;
        let recovery_code = vc.setup_vault("StrongPassphrase!42", initial).unwrap();
        assert_eq!(recovery_code.len(), 64);
        assert!(vc.is_vault_setup());
        assert!(!vc.is_locked());
        assert!(VaultCrypto::is_v4_file(&path));

        // Lock clears key state.
        vc.lock();
        assert!(vc.is_locked());
        assert!(vc.get_recovery_code().is_none());

        // Wrong password fails.
        assert!(vc.unlock_vault("WrongPassword!").is_err());
        assert!(vc.is_locked());

        // Correct password unlocks.
        let unlocked = vc.unlock_vault("StrongPassphrase!42").unwrap();
        assert_eq!(unlocked, initial);
        assert_eq!(vc.get_recovery_code().as_deref(), Some(recovery_code.as_str()));

        // Recovery key unlock works.
        vc.lock();
        let recovered = vc.unlock_with_recovery_code(&recovery_code).unwrap();
        assert_eq!(recovered, initial);

        let _ = fs::remove_file(&path);
    }

    #[test]
    fn test_v4_change_password_and_rotate_recovery_preserves_attachments() {
        let path = test_vault_path("rekey");
        let mut vc = VaultCrypto::new_with_kdf(&path, 8192, 1, 1);
        let old_rk = vc.setup_vault("InitialPass#99", r#"{"firearms":[]}"#).unwrap();

        let sample_attachment = b"binary-tax-stamp-pdf-bytes";
        let enc_attachment = vc.encrypt_bytes(sample_attachment).unwrap();
        assert_eq!(&enc_attachment[..4], ATTACHMENT_MAGIC);
        assert_eq!(vc.decrypt_bytes(&enc_attachment).unwrap(), sample_attachment);

        // Wrong current password rejected.
        assert!(vc.change_password("WrongPass!", "UpdatedPass#88", false).is_err());

        // Change password + rotate recovery key.
        let new_rk = vc
            .change_password("InitialPass#99", "UpdatedPass#88", true)
            .unwrap()
            .expect("new recovery key expected");
        assert_ne!(new_rk, old_rk);

        // Old password and old recovery key both fail now.
        vc.lock();
        assert!(vc.unlock_vault("InitialPass#99").is_err());
        assert!(vc.unlock_with_recovery_code(&old_rk).is_err());

        // New password unlocks AND previously encrypted attachment still decrypts.
        vc.unlock_vault("UpdatedPass#88").unwrap();
        assert_eq!(vc.decrypt_bytes(&enc_attachment).unwrap(), sample_attachment);

        // Tampered attachment fails authentication.
        let mut tampered = enc_attachment.clone();
        let last = tampered.len() - 1;
        tampered[last] ^= 0xff;
        assert!(vc.decrypt_bytes(&tampered).is_err());

        let _ = fs::remove_file(&path);
    }

    #[test]
    fn test_legacy_v2_v3_one_way_decryption() {
        let path = test_vault_path("legacy_v3");
        let mut rng = rand::rng();
        let mut mk = [0u8; 32];
        let mut salt = [0u8; 16];
        let mut iv = [0u8; 12];
        let mut data_iv = [0u8; 12];
        rng.fill_bytes(&mut mk);
        rng.fill_bytes(&mut salt);
        rng.fill_bytes(&mut iv);
        rng.fill_bytes(&mut data_iv);

        let mut derived = [0u8; 32];
        pbkdf2::pbkdf2_hmac::<sha2::Sha256>(b"LegacyPass123!", &salt, LEGACY_PBKDF2_ROUNDS, &mut derived);

        let mk_cipher = Aes256Gcm::new_from_slice(&derived).unwrap();
        let mk_ct = mk_cipher.encrypt(&Nonce::from(iv), mk.as_ref()).unwrap();
        let (enc_mk, mk_tag) = mk_ct.split_at(mk_ct.len() - 16);

        let payload = r#"{"schemaVersion":2,"firearms":[{"id":7,"make":"Glock","model":"19"}]}"#;
        let data_cipher = Aes256Gcm::new_from_slice(&mk).unwrap();
        let data_ct = data_cipher.encrypt(&Nonce::from(data_iv), payload.as_bytes()).unwrap();
        let (enc_data, data_tag) = data_ct.split_at(data_ct.len() - 16);

        let legacy_json = serde_json::json!({
            "vault": {
                "salt": hex::encode(salt),
                "iv": hex::encode(iv),
                "authTag": hex::encode(mk_tag),
                "encryptedMasterKey": hex::encode(enc_mk),
            },
            "dataIv": hex::encode(data_iv),
            "dataAuthTag": hex::encode(data_tag),
            "encryptedData": hex::encode(enc_data),
        });
        fs::write(&path, serde_json::to_string_pretty(&legacy_json).unwrap()).unwrap();

        assert!(VaultCrypto::is_legacy_v2_v3_file(&path));
        assert!(!VaultCrypto::is_v4_file(&path));

        let (dec_pw, key_pw) =
            VaultCrypto::decrypt_legacy_v2_v3_file(&path, "LegacyPass123!", false).unwrap();
        assert_eq!(dec_pw, payload);
        assert_eq!(*key_pw, mk);

        let (dec_rc, _) =
            VaultCrypto::decrypt_legacy_v2_v3_file(&path, &hex::encode(mk), true).unwrap();
        assert_eq!(dec_rc, payload);

        let _ = fs::remove_file(&path);
    }

    #[test]
    fn test_setup_vault_refuses_overwrite_and_validates_kdf_params() {
        let path = test_vault_path("no_overwrite");
        let mut vc = VaultCrypto::new_with_kdf(&path, 8192, 1, 1);
        vc.setup_vault("OriginalPass#1", r#"{"firearms":[{"id":1}]}"#).unwrap();

        let mut vc2 = VaultCrypto::new_with_kdf(&path, 8192, 1, 1);
        assert!(vc2.setup_vault("OverwriteAttempt#2", r#"{"firearms":[]}"#).is_err());

        vc.lock();
        let unlocked = vc.unlock_vault("OriginalPass#1").unwrap();
        assert!(unlocked.contains(r#""id":1"#));
        assert!(vc.header.is_some());
        assert!(vc.get_recovery_code().is_some());

        let kdf = |alg: &str, mem: u32, iters: u32, par: u32| KdfParams {
            algorithm: alg.to_string(),
            version: 19,
            memory_kib: mem,
            iterations: iters,
            parallelism: par,
            salt: "00".to_string(),
        };

        assert!(VaultCrypto::validate_kdf_params(&kdf("pbkdf2", 65536, 3, 1)).is_err());
        assert!(VaultCrypto::validate_kdf_params(&kdf("argon2id", 0, 3, 1)).is_err());
        assert!(VaultCrypto::validate_kdf_params(&kdf("argon2id", 1_048_577, 3, 1)).is_err());
        assert!(VaultCrypto::validate_kdf_params(&kdf("argon2id", 65536, 0, 1)).is_err());
        assert!(VaultCrypto::validate_kdf_params(&kdf("argon2id", 65536, 65, 1)).is_err());
        assert!(VaultCrypto::validate_kdf_params(&kdf("argon2id", 65536, 3, 0)).is_err());
        assert!(VaultCrypto::validate_kdf_params(&kdf("argon2id", 65536, 3, 17)).is_err());
        assert!(VaultCrypto::validate_kdf_params(&kdf("argon2id", 65536, 3, 1)).is_ok());

        let _ = fs::remove_file(&path);
    }
}
