use super::{CURRENT, SUPPORTED, Version, negotiate};

const fn v(major: u32, minor: u32) -> Version {
    Version { major, minor }
}

#[test]
fn negotiate_same_version_agrees_on_it() {
    assert_eq!(negotiate(&[v(1, 0)], &[v(1, 0)]), Some(v(1, 0)));
}

#[test]
fn negotiate_newer_client_minor_settles_on_the_daemon_minor() {
    assert_eq!(negotiate(&[v(1, 2)], &[v(1, 5)]), Some(v(1, 2)));
}

#[test]
fn negotiate_older_client_minor_settles_on_the_client_minor() {
    assert_eq!(negotiate(&[v(1, 4)], &[v(1, 1)]), Some(v(1, 1)));
}

#[test]
fn negotiate_picks_the_newest_shared_major() {
    assert_eq!(negotiate(&[v(2, 0), v(1, 3)], &[v(1, 3), v(2, 1)]), Some(v(2, 0)));
}

#[test]
fn negotiate_client_on_the_previous_major_still_connects() {
    assert_eq!(negotiate(&[v(2, 0), v(1, 3)], &[v(1, 1)]), Some(v(1, 1)));
}

#[test]
fn negotiate_no_shared_major_fails() {
    assert_eq!(negotiate(&[v(2, 0)], &[v(1, 9)]), None);
    assert_eq!(negotiate(&[v(1, 0)], &[]), None);
}

#[test]
fn supported_serves_protocol_two_clients() {
    assert_eq!(CURRENT, v(2, 8));
    assert_eq!(negotiate(SUPPORTED, &[CURRENT]), Some(CURRENT));
    assert_eq!(negotiate(SUPPORTED, &[v(2, 6)]), Some(v(2, 6)));
    assert_eq!(negotiate(SUPPORTED, &[v(2, 5)]), Some(v(2, 5)));
    assert_eq!(negotiate(SUPPORTED, &[v(2, 4)]), Some(v(2, 4)));
    assert_eq!(negotiate(SUPPORTED, &[v(2, 3)]), Some(v(2, 3)));
    assert_eq!(negotiate(SUPPORTED, &[v(2, 1)]), Some(v(2, 1)));
    assert_eq!(negotiate(SUPPORTED, &[v(2, 0)]), Some(v(2, 0)));
}

/// Protocol 1 shipped in no release, so a client still on it is told to update.
#[test]
fn supported_refuses_protocol_one_clients() {
    assert_eq!(negotiate(SUPPORTED, &[v(1, 6)]), None);
    assert_eq!(negotiate(SUPPORTED, &[v(1, 0)]), None);
}

#[test]
fn version_displays_as_major_dot_minor() {
    assert_eq!(v(1, 4).to_string(), "1.4");
}
