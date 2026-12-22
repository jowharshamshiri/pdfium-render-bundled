//! Which PDFium a build links: the pinned recipe, the sysroot it is compiled
//! against, and the identity a built library is known by.
//!
//! Apart from `build.rs` so that `tests/recipe.rs` can hold it to account: a
//! changed identity costs whoever builds next hours, and replaces the library
//! they had.

use std::collections::hash_map::DefaultHasher;
use std::hash::{Hash, Hasher};
use std::path::{Path, PathBuf};

/// The recipe `pdfium-bundle.txt` pins.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Recipe {
    pub repo: String,
    /// The recipe revision that is cloned and run.
    pub tag: String,
    /// The first recipe revision that builds the library `tag` builds. A
    /// revision that changes how a library is built, and not what is in it,
    /// moves `tag` alone, and every library already built is still the one
    /// wanted.
    pub library: String,
}

impl Recipe {
    pub fn parse(text: &str) -> Result<Self, String> {
        let (mut repo, mut tag, mut library) = (String::new(), String::new(), String::new());
        for line in text
            .lines()
            .map(str::trim)
            .filter(|line| !line.is_empty() && !line.starts_with('#'))
        {
            let (key, value) = line
                .split_once('=')
                .ok_or_else(|| format!("line '{line}' is not key = value"))?;
            let field = match key.trim() {
                "repo" => &mut repo,
                "tag" => &mut tag,
                "library" => &mut library,
                other => return Err(format!("unknown key '{other}'")),
            };
            *field = value.trim().to_string();
        }
        for (key, value) in [("repo", &repo), ("tag", &tag), ("library", &library)] {
            if value.is_empty() {
                return Err(format!(
                    "`{key}` is not pinned: an unpinned recipe would produce a different library \
                     on different days"
                ));
            }
        }
        Ok(Self { repo, tag, library })
    }

    /// What the built library depends on: the recipe that builds it, the
    /// platform and, for a build against one, the sysroot's headers
    /// ([`sysroot_digest`]). With no sysroot nothing about one is hashed, so
    /// the identity is what it was before a sysroot could be named.
    pub fn identity(&self, target: &str, sysroot: Option<&str>) -> String {
        let mut hasher = DefaultHasher::new();
        self.repo.hash(&mut hasher);
        self.library.hash(&mut hasher);
        target.hash(&mut hasher);
        if let Some(digest) = sysroot {
            "sysroot".hash(&mut hasher);
            digest.hash(&mut hasher);
        }
        format!("{:016x}", hasher.finish())
    }
}

/// The variable a Linux build names its sysroot in: the target's C flags,
/// which every crate that compiles C reads.
pub fn flags_variable(target: &str) -> String {
    format!("CFLAGS_{}", target.replace('-', "_"))
}

/// The sysroot `flags` (the value of [`flags_variable`]) name for `target`
/// with `--sysroot`, the last one named as a compiler takes it. `None` where
/// they name none, and for a target that is not Linux, which has no recipe for
/// one. One that has no C library headers is refused, naming it.
pub fn named_sysroot(target: &str, flags: &str) -> Result<Option<PathBuf>, String> {
    if !target.contains("-linux-") {
        return Ok(None);
    }
    let mut named = None;
    let mut words = flags.split_whitespace();
    while let Some(word) = words.next() {
        if let Some(path) = word.strip_prefix("--sysroot=") {
            named = Some(path);
        } else if word == "--sysroot" {
            named = Some(words.next().unwrap_or(""));
        }
    }
    let Some(named) = named else { return Ok(None) };
    let sysroot = PathBuf::from(named);
    if !sysroot.is_absolute() || !sysroot.join("usr/include/features.h").is_file() {
        return Err(format!(
            "{} names the sysroot '{named}', which is not the absolute path of a directory with a \
             C library's headers (usr/include/features.h)",
            flags_variable(target)
        ));
    }
    Ok(Some(sysroot))
}

/// The headers of `sysroot`, as one word: every file under `usr/include`, by
/// its path and contents. What a static library is compiled against decides
/// what it refers to, and nothing else of a sysroot does, so the same sysroot
/// in another place is the same one.
pub fn sysroot_digest(sysroot: &Path) -> Result<String, String> {
    let root = sysroot.join("usr/include");
    let mut files = Vec::new();
    let mut pending = vec![root.clone()];
    while let Some(dir) = pending.pop() {
        let entries = std::fs::read_dir(&dir).map_err(|e| format!("reading {}: {e}", dir.display()))?;
        for entry in entries {
            let path = entry.map_err(|e| format!("reading {}: {e}", dir.display()))?.path();
            let kind = std::fs::symlink_metadata(&path)
                .map_err(|e| format!("reading {}: {e}", path.display()))?
                .file_type();
            if kind.is_dir() {
                pending.push(path);
            } else {
                files.push((path, kind.is_symlink()));
            }
        }
    }
    files.sort();
    let mut hasher = DefaultHasher::new();
    for (path, is_link) in files {
        let relative = path.strip_prefix(&root).expect("it was found under the root");
        relative.to_string_lossy().hash(&mut hasher);
        if is_link {
            std::fs::read_link(&path)
                .map_err(|e| format!("reading {}: {e}", path.display()))?
                .to_string_lossy()
                .hash(&mut hasher);
        } else {
            std::fs::read(&path)
                .map_err(|e| format!("reading {}: {e}", path.display()))?
                .hash(&mut hasher);
        }
    }
    Ok(format!("{:016x}", hasher.finish()))
}

/// Where the library known by `identity` is. `named` is the directory the
/// caller gives for it (`PDFIUM_BUNDLE_DIST_DIR`), and `out` cargo's own. A
/// library built against a sysroot has a directory of its own beside `named`:
/// builds with and without one alternate on a machine, and in one directory
/// each would replace the other's hours of work.
pub fn dist_dir(named: Option<&Path>, out: &Path, identity: &str, against_sysroot: bool) -> PathBuf {
    match named {
        Some(dir) if against_sysroot => {
            let mut name = dir.file_name().unwrap_or_default().to_os_string();
            name.push(format!("-sysroot-{identity}"));
            dir.with_file_name(name)
        }
        Some(dir) => dir.to_path_buf(),
        None => out.join(format!("pdfium-dist-{identity}")),
    }
}
