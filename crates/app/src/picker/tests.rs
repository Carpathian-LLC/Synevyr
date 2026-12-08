use super::chosen;

#[test]
fn chosen_of_a_picked_file_is_its_path_as_text() {
    let path = std::env::temp_dir().join("files-server");
    let expected = path.to_str().unwrap().to_owned();
    assert_eq!(chosen(Some(path)).unwrap(), Some(expected));
}

#[test]
fn chosen_of_a_closed_picker_is_none() {
    assert_eq!(chosen(None).unwrap(), None);
}

#[cfg(unix)]
#[test]
fn chosen_of_a_path_that_isnt_unicode_fails_at_the_command() {
    use std::os::unix::ffi::OsStringExt;
    let path = std::ffi::OsString::from_vec(b"/opt/\xff-server".to_vec()).into();
    let error = chosen(Some(path)).unwrap_err();
    assert!(matches!(error, synevyr_client::ClientError::NotUnicode { .. }), "{error}");
    assert_eq!(error.field().as_deref(), Some("/server/command"));
}
