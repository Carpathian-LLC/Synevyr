use std::cell::Cell;
use std::fs;
use std::path::Path;

use anyhow::bail;

use super::{Pin, fetch_with};
use crate::tests::TempTree;

/// The SHA-256 of the three bytes `abc`, from FIPS 180-2's first example.
const ABC: &str = "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad";

const PIN: Pin =
    Pin { archive: "runtime.zip", url: "https://example.test/runtime.zip", sha256: ABC };

#[test]
fn fetch_with_archive_already_matching_downloads_nothing() {
    let tree = TempTree::new("python-kept");
    tree.write("cache/runtime.zip", "abc");
    let fetched = Cell::new(false);
    let archive = fetch_with(&tree.path().join("cache"), &PIN, |_, _| {
        fetched.set(true);
        Ok(())
    })
    .unwrap();
    assert!(!fetched.get());
    assert_eq!(archive, tree.path().join("cache/runtime.zip"));
}

#[test]
fn fetch_with_archive_missing_downloads_it_from_the_pinned_address() {
    let tree = TempTree::new("python-missing");
    let archive = fetch_with(&tree.path().join("cache"), &PIN, |url, to: &Path| {
        assert_eq!(url, PIN.url);
        fs::write(to, "abc")?;
        Ok(())
    })
    .unwrap();
    assert_eq!(fs::read_to_string(archive).unwrap(), "abc");
}

#[test]
fn fetch_with_archive_that_changed_downloads_it_again() {
    let tree = TempTree::new("python-changed");
    tree.write("cache/runtime.zip", "abd");
    let archive = fetch_with(&tree.path().join("cache"), &PIN, |_, to: &Path| {
        fs::write(to, "abc")?;
        Ok(())
    })
    .unwrap();
    assert_eq!(fs::read_to_string(archive).unwrap(), "abc");
}

#[test]
fn fetch_with_download_whose_hash_differs_fails_and_keeps_nothing() {
    let tree = TempTree::new("python-wrong");
    let cache = tree.path().join("cache");
    let error = fetch_with(&cache, &PIN, |_, to: &Path| {
        fs::write(to, "not the pinned bytes")?;
        Ok(())
    })
    .unwrap_err();
    assert!(format!("{error:#}").contains(ABC), "{error:#}");
    assert_eq!(fs::read_dir(&cache).unwrap().count(), 0);
}

#[test]
fn fetch_with_failed_download_keeps_nothing() {
    let tree = TempTree::new("python-failed");
    let cache = tree.path().join("cache");
    let error = fetch_with(&cache, &PIN, |_, to: &Path| {
        fs::write(to, "half")?;
        bail!("the network went away")
    })
    .unwrap_err();
    assert!(format!("{error:#}").contains("the network went away"), "{error:#}");
    assert_eq!(fs::read_dir(&cache).unwrap().count(), 0);
}
