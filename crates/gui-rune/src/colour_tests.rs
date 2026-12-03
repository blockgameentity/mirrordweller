//! The digest, checked against the published MD5 test vectors.

use super::*;

fn hex(bytes: [u8; 16]) -> String {
    bytes.iter().map(|byte| format!("{byte:02x}")).collect()
}

#[test]
fn the_digest_matches_the_rfc_1321_vectors() {
    assert_eq!(hex(md5("")), "d41d8cd98f00b204e9800998ecf8427e");
    assert_eq!(hex(md5("a")), "0cc175b9c0f1b6a831c399e269772661");
    assert_eq!(hex(md5("abc")), "900150983cd24fb0d6963f7d28e17f72");
    assert_eq!(hex(md5("message digest")), "f96b697d7cb7938d525a2f31aaf161d0");
    assert_eq!(
        hex(md5("abcdefghijklmnopqrstuvwxyz")),
        "c3fcd3d76192e4007dfb496cca67e13b"
    );
    assert_eq!(hex(md5("12345678901234567890123456789012345678901234567890123456789012345678901234567890")), "57edf4a22be3c955ac49da2e2107b67a");
}

#[test]
fn the_colour_is_two_bytes_of_the_digest() {
    let id = "usr_00000000-0000-0000-0000-000000000000";
    let hash = md5(id);
    assert_eq!(
        colour_from_user_id(id),
        (u32::from(hash[3]) << 8) | u32::from(hash[4])
    );
    // The same id always gives the same colour, and it fits two bytes.
    assert_eq!(colour_from_user_id(id), colour_from_user_id(id));
    assert!(colour_from_user_id("") <= 0xFFFF);
}

