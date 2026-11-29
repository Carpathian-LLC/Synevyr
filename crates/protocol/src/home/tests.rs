use super::Home;

#[test]
fn home_files_live_under_its_root() {
    let home = Home::at("/tmp/synevyr-a");
    assert_eq!(home.state_file(), std::path::Path::new("/tmp/synevyr-a/state.sqlite3"));
    if cfg!(unix) {
        assert_eq!(home.endpoint().unwrap(), std::path::Path::new("/tmp/synevyr-a/synevyr.sock"));
    }
}

#[cfg(unix)]
#[test]
fn endpoint_longer_than_a_unix_socket_allows_is_an_error_naming_the_limit() {
    let fits = format!("/{}", "a".repeat(103 - "/synevyr.sock".len() - 1));
    assert_eq!(Home::at(&fits).endpoint().unwrap().as_os_str().len(), 103);
    let error = Home::at(format!("{fits}b")).endpoint().unwrap_err().to_string();
    assert!(error.contains("103") && error.contains("--home"), "{error}");
}

#[test]
fn fingerprint_is_the_published_fnv1a_hash() {
    assert_eq!(Home::at("").fingerprint(), 0xcbf2_9ce4_8422_2325);
    assert_eq!(Home::at("a").fingerprint(), 0xaf63_dc4c_8601_ec8c);
}

#[test]
fn fingerprint_differs_between_homes() {
    assert_ne!(Home::at("/tmp/a").fingerprint(), Home::at("/tmp/b").fingerprint());
}

#[test]
fn discover_finds_a_home_for_this_user() {
    assert!(Home::discover().unwrap().root().is_absolute());
}
