//! `src/shared/constants/profileLimits.ts`.

/// `PROFILE_LIST_LIMIT`: how many entries a profile's list section shows
/// before it truncates.
pub const PROFILE_LIST_LIMIT: usize = 3;

/// `MAX_IMAGE_UPLOAD_BYTES`, from `imageUpload.ts`.
pub const MAX_IMAGE_UPLOAD_BYTES: u64 = 20_000_000;

/// `IMAGE_UPLOAD_ACCEPT`: the MIME types the file picker offers.
pub const IMAGE_UPLOAD_ACCEPT: &str =
    "image/png,image/jpeg,image/webp,image/gif,image/bmp";

/// The extensions that accept list covers, for the picker's filter.
pub const IMAGE_UPLOAD_EXTENSIONS: &[&str] = &["png", "jpg", "jpeg", "webp", "gif", "bmp"];

/// Whether an upload of `bytes` is within `MAX_IMAGE_UPLOAD_BYTES`.
#[must_use]
pub fn is_upload_size_ok(bytes: u64) -> bool {
    bytes <= MAX_IMAGE_UPLOAD_BYTES
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_upload_limit_is_inclusive_and_matches_the_accept_list() {
        assert!(is_upload_size_ok(0));
        assert!(is_upload_size_ok(MAX_IMAGE_UPLOAD_BYTES));
        assert!(!is_upload_size_ok(MAX_IMAGE_UPLOAD_BYTES + 1));
        assert_eq!(PROFILE_LIST_LIMIT, 3);
        let accept: Vec<&str> = IMAGE_UPLOAD_ACCEPT.split(',').collect();
        assert_eq!(accept.len(), IMAGE_UPLOAD_EXTENSIONS.len());
        assert_eq!(accept[0], "image/png");
        assert_eq!(accept[accept.len() - 1], "image/bmp");
    }
}

