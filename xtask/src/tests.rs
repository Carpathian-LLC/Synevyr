//! The fixture every xtask module's tests share: a throwaway repository tree.

use std::fs;
use std::path::{Path, PathBuf};

/// The expected value of a check that finds nothing. Comparing against it, rather than asserting
/// `is_empty()`, shows what was found when a test fails.
pub(crate) const NONE: [&str; 0] = [];

/// A temp folder unique to one test, removed when the test ends.
pub(crate) struct TempTree {
    root: PathBuf,
}

impl TempTree {
    /// An empty tree whose folder name includes `name` and the test process id.
    pub(crate) fn new(name: &str) -> Self {
        let root = std::env::temp_dir().join(format!("xtask-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&root);
        fs::create_dir_all(&root).unwrap();
        Self { root }
    }

    /// Writes `contents` to `relative`, creating its folders.
    pub(crate) fn write(&self, relative: &str, contents: &str) -> &Self {
        let path = self.root.join(relative);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, contents).unwrap();
        self
    }

    pub(crate) fn path(&self) -> &Path {
        &self.root
    }
}

impl Drop for TempTree {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.root);
    }
}
