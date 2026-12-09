use super::{ARCHIVE, SHA256, URL, VERSION, digest};

#[test]
fn digest_of_file_is_its_lowercase_hex_sha256() {
    let folder = tempfile::tempdir().unwrap();
    let path = folder.path().join("abc.txt");
    std::fs::write(&path, "abc").unwrap();
    // FIPS 180-2's first example.
    let abc = "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad";
    assert_eq!(digest(&path).unwrap(), abc);
}

#[test]
fn digest_of_missing_file_fails() {
    let folder = tempfile::tempdir().unwrap();
    assert!(digest(&folder.path().join("missing.zip")).is_err());
}

#[test]
fn pin_names_one_version_in_every_place() {
    assert!(ARCHIVE.starts_with(&format!("python-{VERSION}-")));
    assert!(URL.ends_with(&format!("/v{VERSION}/{ARCHIVE}")));
    assert!(URL.starts_with("https://"));
    assert_eq!(SHA256.len(), 64);
    assert!(SHA256.chars().all(|c| c.is_ascii_digit() || ('a'..='f').contains(&c)));
}
