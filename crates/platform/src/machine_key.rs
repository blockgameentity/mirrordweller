use sha2::{Digest, Sha256};

const SECRETS_KEY_CONTEXT: &[u8] = b"vrcx-0-secrets-v1";

fn derive_key(machine_id: &str) -> [u8; 32] {
    let mut hasher = Sha256::new();
    hasher.update(SECRETS_KEY_CONTEXT);
    hasher.update(machine_id.as_bytes());
    hasher.finalize().into()
}

#[cfg(not(any(target_os = "android", target_os = "ios")))]
fn machine_id() -> Result<String, crate::Error> {
    machine_uid::get().map_err(|error| crate::Error::Custom(error.to_string()))
}

/// Phones tell an app no machine id, so a random one stands in for it, kept in the private
/// folder and never sent anywhere.
#[cfg(any(target_os = "android", target_os = "ios"))]
fn machine_id() -> Result<String, crate::Error> {
    key_file::read_or_create(&crate::app_paths::default_app_data_dir()?)
}

pub fn derive_secrets_key() -> Option<[u8; 32]> {
    let machine_id = match machine_id() {
        Ok(machine_id) => machine_id,
        Err(error) => {
            tracing::warn!(error = %error, "failed to read machine id for secrets-at-rest encryption");
            return None;
        }
    };
    let machine_id = machine_id.trim();
    if machine_id.is_empty() {
        tracing::warn!("machine id is empty; secrets-at-rest encryption will be unavailable");
        return None;
    }
    Some(derive_key(machine_id))
}

#[cfg(any(test, target_os = "android", target_os = "ios"))]
mod key_file {
    use std::io::Write;
    use std::path::Path;

    use crate::Error;

    const FILE: &str = "VRCX-0.secrets-key";

    /// The random id kept in `dir`, made on the first start.
    pub fn read_or_create(dir: &Path) -> Result<String, Error> {
        let path = dir.join(FILE);
        match std::fs::read_to_string(&path) {
            Ok(id) if !id.trim().is_empty() => return Ok(id),
            Ok(_) => {}
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => {}
            Err(error) => return Err(error.into()),
        }
        let mut bytes = [0u8; 32];
        getrandom::fill(&mut bytes).map_err(|error| Error::Custom(error.to_string()))?;
        let id: String = bytes.iter().map(|byte| format!("{byte:02x}")).collect();
        std::fs::create_dir_all(dir)?;
        // Written beside and renamed: a half-written id would lock the user out later.
        let temporary = path.with_extension("tmp");
        let mut options = std::fs::OpenOptions::new();
        options.write(true).create(true).truncate(true);
        #[cfg(unix)]
        std::os::unix::fs::OpenOptionsExt::mode(&mut options, 0o600);
        let mut file = options.open(&temporary)?;
        file.write_all(id.as_bytes())?;
        file.sync_all()?;
        drop(file);
        std::fs::rename(&temporary, &path)?;
        Ok(id)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn key_derivation_is_deterministic_and_context_bound() {
        assert_eq!(
            derive_key("machine-a"),
            [
                0xea, 0x1e, 0x62, 0x1b, 0x6c, 0x28, 0x4d, 0xe6, 0xa1, 0x0c, 0x5b, 0xfe, 0xe4, 0x31,
                0x77, 0x63, 0x1b, 0x7c, 0xb5, 0x6e, 0x57, 0x37, 0x9f, 0xd8, 0x7b, 0x46, 0xae, 0x99,
                0xe1, 0x6c, 0x4f, 0xc1,
            ]
        );
        assert_ne!(derive_key("machine-a"), derive_key("machine-b"));
    }

    #[test]
    fn a_key_file_is_random_and_stays_the_same() {
        let base =
            std::env::temp_dir().join(format!("mirrordweller-key-file-{}", std::process::id()));
        let first = key_file::read_or_create(&base.join("a")).unwrap();
        assert_eq!(first.len(), 64);
        assert_eq!(key_file::read_or_create(&base.join("a")).unwrap(), first);
        assert_ne!(key_file::read_or_create(&base.join("b")).unwrap(), first);
        std::fs::remove_dir_all(&base).unwrap();
    }
}
