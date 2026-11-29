//! `cargo xtask index`: the generated indexes. The function index lists every crate's public
//! functions so anyone about to write a function can find the one that already exists; the
//! method index lists the protocol's methods.

mod methods;
#[cfg(test)]
mod tests;

use std::fmt::Write as _;
use std::fs;
use std::path::Path;

use anyhow::{Context, Result, bail};
use syn::{Attribute, Expr, ExprLit, ImplItem, Item, ItemImpl, Lit, Meta, Type, Visibility};

use crate::walk;

/// Where the generated index lives.
pub(crate) const INDEX: &str = "Documentation/agent/indexes/functions.md";
const CRATES: &str = "crates";
/// Test code is not part of any crate's surface, matching what the hooks treat as tests.
const TEST_FOLDERS: &[&str] = &["/tests/", "/benches/", "/fuzz/"];
const NO_DOC: &str = "(no doc comment)";

const HEADER: &str = "# Function index\n\n\
Every public function in `crates/`, by file. `cargo xtask index` generates this file from the \
source, so never edit it by hand: `cargo xtask check` fails when it doesn't match.\n";
const FOOTER: &str = "## Keywords\n\n\
function index, public functions, search before writing, reuse, generated, xtask index\n";

/// One public function: its name as a caller writes it, and the summary of its doc comment.
#[derive(Debug, PartialEq, Eq)]
pub(crate) struct Function {
    pub(crate) name: String,
    pub(crate) summary: String,
}

/// Makes one index's text from the repository at the given root.
type Render = fn(&Path) -> Result<String>;

/// Every generated index and where it lives.
const INDEXES: &[(&str, Render)] = &[(INDEX, render_repo), (methods::INDEX, methods::render_repo)];

/// Regenerates every index from the source.
///
/// # Errors
///
/// Fails when a source file can't be read or parsed, or an index can't be written.
pub(crate) fn write(root: &Path) -> Result<()> {
    for (index, render) in INDEXES {
        let path = root.join(index);
        fs::write(&path, render(root)?)
            .with_context(|| format!("could not write {}", path.display()))?;
    }
    Ok(())
}

/// Confirms every index on disk matches the source.
///
/// # Errors
///
/// Fails naming each index that is missing or stale, or when a source file can't be read or
/// parsed.
pub(crate) fn verify(root: &Path) -> Result<()> {
    let mut stale = Vec::new();
    for (index, render) in INDEXES {
        let expected = render(root)?;
        if fs::read_to_string(root.join(index)).ok().as_deref() != Some(expected.as_str()) {
            stale.push(*index);
        }
    }
    if !stale.is_empty() {
        bail!(
            "{} does not match the source. Run `cargo xtask index` and include the result",
            stale.join(" and ")
        );
    }
    Ok(())
}

fn render_repo(root: &Path) -> Result<String> {
    let mut files = Vec::new();
    for path in walk::files(&root.join(CRATES), "rs")? {
        let shown = walk::display(root, &path);
        if is_test_code(&shown) {
            continue;
        }
        let source =
            fs::read_to_string(&path).with_context(|| format!("could not read {shown}"))?;
        let functions =
            public_functions(&source).with_context(|| format!("could not parse {shown}"))?;
        if !functions.is_empty() {
            files.push((shown, functions));
        }
    }
    Ok(render(&files))
}

fn is_test_code(path: &str) -> bool {
    path.ends_with("/tests.rs") || TEST_FOLDERS.iter().any(|folder| path.contains(folder))
}

/// The index text for `files`, each a repo-relative path and the public functions it defines.
#[must_use]
pub(crate) fn render(files: &[(String, Vec<Function>)]) -> String {
    let mut text = String::from(HEADER);
    if files.is_empty() {
        text.push_str("\nNo crate defines a public function yet.\n");
    }
    for (path, functions) in files {
        let _ = write!(text, "\n## `{path}`\n\n");
        for function in functions {
            let _ = writeln!(text, "- `{}`: {}", function.name, function.summary);
        }
    }
    text.push('\n');
    text.push_str(FOOTER);
    text
}

/// The public free functions, public inherent methods and functions of public inline modules
/// in one Rust source file, in source order.
///
/// # Errors
///
/// Fails when `source` is not valid Rust.
pub(crate) fn public_functions(source: &str) -> syn::Result<Vec<Function>> {
    let file = syn::parse_file(source)?;
    let mut found = Vec::new();
    collect_items(&file.items, "", &mut found);
    Ok(found)
}

fn collect_items(items: &[Item], prefix: &str, found: &mut Vec<Function>) {
    for item in items {
        if let Item::Fn(function) = item
            && is_public(&function.vis)
        {
            found.push(entry(prefix, &function.sig.ident, &function.attrs));
        } else if let Item::Impl(block) = item
            && block.trait_.is_none()
        {
            collect_methods(block, prefix, found);
        } else if let Item::Mod(module) = item
            && is_public(&module.vis)
            && let Some((_, inner)) = &module.content
        {
            collect_items(inner, &format!("{prefix}{}::", module.ident), found);
        }
    }
}

fn collect_methods(block: &ItemImpl, prefix: &str, found: &mut Vec<Function>) {
    let Type::Path(self_type) = block.self_ty.as_ref() else {
        return;
    };
    let Some(type_name) = self_type.path.segments.last() else {
        return;
    };
    let prefix = format!("{prefix}{}::", type_name.ident);
    for member in &block.items {
        if let ImplItem::Fn(method) = member
            && is_public(&method.vis)
        {
            found.push(entry(&prefix, &method.sig.ident, &method.attrs));
        }
    }
}

fn entry(prefix: &str, name: &syn::Ident, attrs: &[Attribute]) -> Function {
    Function { name: format!("{prefix}{name}"), summary: summary(attrs) }
}

fn is_public(visibility: &Visibility) -> bool {
    matches!(visibility, Visibility::Public(_))
}

/// The first paragraph of the doc comment on one line, as rustdoc shows a summary, so a
/// sentence wrapped at the column limit is never cut in half.
fn summary(attrs: &[Attribute]) -> String {
    let lines: Vec<String> = attrs
        .iter()
        .filter_map(doc_text)
        .flat_map(|text| text.split('\n').map(|line| line.trim().to_owned()).collect::<Vec<_>>())
        .collect();
    let paragraph: Vec<String> = lines
        .into_iter()
        .skip_while(String::is_empty)
        .take_while(|line| !line.is_empty())
        .collect();
    if paragraph.is_empty() { NO_DOC.to_owned() } else { paragraph.join(" ") }
}

/// The text of one `///` line or `#[doc = "..."]` attribute.
fn doc_text(attr: &Attribute) -> Option<String> {
    if attr.path().is_ident("doc")
        && let Meta::NameValue(pair) = &attr.meta
        && let Expr::Lit(ExprLit { lit: Lit::Str(text), .. }) = &pair.value
    {
        return Some(text.value());
    }
    None
}
