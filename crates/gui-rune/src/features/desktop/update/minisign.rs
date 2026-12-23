//! The minisign check Tauri's updater made: the file's signature and the trusted
//! comment's signature, both against the key built into the release.

use std::fs::File;
use std::io::Read;
use std::path::Path;

use rustls::pki_types::alg_id;

use super::blake2b::Blake2b;

const KEY_LEN: usize = 2 + 8 + 32;
const SIGNATURE_LEN: usize = 2 + 8 + 64;
const TRUSTED_PREFIX: &str = "trusted comment: ";

pub struct PublicKey {
    id: [u8; 8],
    key: [u8; 32],
}

/// Both arguments of the Tauri config and manifest are base64 of a whole minisign file.
pub fn public_key(encoded: &str) -> Result<PublicKey, String> {
    let text = text_of(encoded, "public key")?;
    let line = text
        .lines()
        .nth(1)
        .ok_or("The updater public key is incomplete.")?;
    let bytes = base64(line).ok_or("The updater public key is not valid base64.")?;
    if bytes.len() != KEY_LEN || &bytes[..2] != b"Ed" {
        return Err("The updater public key is not a minisign key.".into());
    }
    let mut key = PublicKey {
        id: [0; 8],
        key: [0; 32],
    };
    key.id.copy_from_slice(&bytes[2..10]);
    key.key.copy_from_slice(&bytes[10..]);
    Ok(key)
}

/// Fails unless `path` is exactly what the key's owner signed.
pub fn verify_file(path: &Path, signature: &str, key: &PublicKey) -> Result<(), String> {
    let text = text_of(signature, "signature")?;
    let mut lines = text.lines().skip(1);
    let (Some(signed), Some(comment), Some(global)) = (lines.next(), lines.next(), lines.next())
    else {
        return Err("The update signature is incomplete.".into());
    };
    let signed = base64(signed).ok_or("The update signature is not valid base64.")?;
    let global = base64(global).ok_or("The update signature is not valid base64.")?;
    let comment = comment
        .strip_prefix(TRUSTED_PREFIX)
        .ok_or("The update signature has no trusted comment.")?;
    if signed.len() != SIGNATURE_LEN || global.len() != 64 {
        return Err("The update signature has the wrong size.".into());
    }
    if signed[2..10] != key.id {
        return Err("The update was signed with a different key.".into());
    }

    let message = match &signed[..2] {
        b"ED" => prehash(path)?.to_vec(),
        b"Ed" => std::fs::read(path).map_err(|error| error.to_string())?,
        _ => return Err("The update signature uses an unknown algorithm.".into()),
    };
    ed25519(&key.key, &message, &signed[10..])?;
    let mut trusted = signed[10..].to_vec();
    trusted.extend_from_slice(comment.as_bytes());
    ed25519(&key.key, &trusted, &global)
}

fn prehash(path: &Path) -> Result<[u8; 64], String> {
    let mut file = File::open(path).map_err(|error| error.to_string())?;
    let mut hash = Blake2b::new();
    let mut buffer = vec![0; 64 * 1024];
    loop {
        match file.read(&mut buffer).map_err(|error| error.to_string())? {
            0 => return Ok(hash.finish()),
            read => hash.update(&buffer[..read]),
        }
    }
}

fn ed25519(key: &[u8], message: &[u8], signature: &[u8]) -> Result<(), String> {
    let provider = rustls::crypto::aws_lc_rs::default_provider();
    let algorithm = provider
        .signature_verification_algorithms
        .all
        .iter()
        .find(|algorithm| algorithm.signature_alg_id() == alg_id::ED25519)
        .ok_or("Ed25519 verification is not available.")?;
    algorithm
        .verify_signature(key, message, signature)
        .map_err(|_| "The update signature does not match the download.".into())
}

fn text_of(encoded: &str, what: &str) -> Result<String, String> {
    base64(encoded.trim())
        .and_then(|bytes| String::from_utf8(bytes).ok())
        .ok_or_else(|| format!("The update {what} is not valid."))
}

/// Standard base64 with optional padding.
fn base64(text: &str) -> Option<Vec<u8>> {
    let text = text.trim().trim_end_matches('=');
    let mut out = Vec::with_capacity(text.len() * 3 / 4);
    let (mut bits, mut count) = (0u32, 0);
    for byte in text.bytes() {
        let value = match byte {
            b'A'..=b'Z' => byte - b'A',
            b'a'..=b'z' => byte - b'a' + 26,
            b'0'..=b'9' => byte - b'0' + 52,
            b'+' => 62,
            b'/' => 63,
            _ => return None,
        };
        bits = (bits << 6) | u32::from(value);
        count += 6;
        if count >= 8 {
            count -= 8;
            out.push((bits >> count) as u8);
        }
    }
    Some(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    // Made with openssl and b2sum from a throwaway key, over `hello update\n`.
    const KEY: &str = "dW50cnVzdGVkIGNvbW1lbnQ6IG1pbmlzaWduIHB1YmxpYyBrZXkKUldRQkFnTUVCUVlIQ0lkSWEvVlJiZHJGb25rUWxySy8rT2FkV3lRLzEzV255RXFrNnBud21ObksK";
    const SIGNATURE: &str = "dW50cnVzdGVkIGNvbW1lbnQ6IHNpZ25hdHVyZQpSVVFCQWdNRUJRWUhDTm0vVjVLSm5wNmJkN2JZUGtvTS8vcWtHcWFhUWtZbW1GbHE0YnpkZWQ1c0tNazIrZ09aRlFuR0tkL1VCVHV6dGc2WElqUTRJY2Z2M0oxczhQdFBSdzg9CnRydXN0ZWQgY29tbWVudDogdGltZXN0YW1wOjE3MDAwMDAwMDAgZmlsZTp0ZXN0CnZGUTJYS3lnRGhMVEQ5OXM5N3VJbU9maURGNXowU3lLenI0UHIwVmZDblRBbHZPUVovd0R1NktmOWhnbUJ6N3Exakl3N2dpYjYrR01HZkgwUGI1NUFnPT0K";

    #[test]
    fn accepts_the_signed_file_and_nothing_else() {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("update.bin");
        let key = public_key(KEY).unwrap();

        std::fs::write(&file, b"hello update\n").unwrap();
        assert_eq!(verify_file(&file, SIGNATURE, &key), Ok(()));

        std::fs::write(&file, b"hello updatf\n").unwrap();
        assert!(verify_file(&file, SIGNATURE, &key).is_err());
        assert!(verify_file(&file, "bm90IGEgc2lnbmF0dXJl", &key).is_err());
    }

    #[test]
    fn a_changed_trusted_comment_is_refused() {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("update.bin");
        std::fs::write(&file, b"hello update\n").unwrap();
        let text = String::from_utf8(base64(SIGNATURE).unwrap()).unwrap();
        let mut key = public_key(KEY).unwrap();

        let forged = encode(text.replace("file:test", "file:tess").as_bytes());
        assert!(verify_file(&file, &forged, &key).is_err());
        key.id[0] ^= 1;
        assert!(verify_file(&file, SIGNATURE, &key).is_err());
    }

    fn encode(bytes: &[u8]) -> String {
        const TABLE: &[u8] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
        let mut out = String::new();
        for chunk in bytes.chunks(3) {
            let mut block = [0; 4];
            block[1..1 + chunk.len()].copy_from_slice(chunk);
            let value = u32::from_be_bytes(block);
            for index in 0..=chunk.len() {
                out.push(TABLE[(value >> (18 - 6 * index) & 63) as usize] as char);
            }
        }
        out
    }
}
