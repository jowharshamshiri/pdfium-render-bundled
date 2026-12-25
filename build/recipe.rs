//! Which PDFium a build links: the pinned recipe, what it is compiled against,
//! and the identity a built library is known by.
//!
//! Apart from `build.rs` so that `tests/recipe.rs` can hold it to account: a
//! changed identity is an archive no longer linked and a long build in its
//! place.

use bundle_archive::{CFlags, Identity};
use std::path::{Path, PathBuf};

/// The recipe `pdfium-bundle.txt` pins.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Recipe {
    pub repo: String,
    /// The recipe revision that is cloned and run.
    pub tag: String,
    /// The first recipe revision that builds the library `tag` builds. A
    /// revision that changes how a library is built, and not what is in it,
    /// moves `tag` alone, and the library already built or released is still
    /// the one wanted.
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

    /// What the built library depends on. The recipe's revision settles
    /// PDFium's own, its configuration, and the oldest macOS it is for.
    pub fn identity(&self, target: &str, sysroot_digest: String) -> Identity {
        Identity {
            library: "pdfium".to_string(),
            source: self.repo.clone(),
            recipe: self.library.clone(),
            target: target.to_string(),
            macos: String::new(),
            flags: String::new(),
            sysroot: sysroot_digest,
        }
    }
}

/// The variable a Linux build names its sysroot in: the target's C flags,
/// which every crate that compiles C reads.
pub fn flags_variable(target: &str) -> String {
    format!("CFLAGS_{}", target.replace('-', "_"))
}

/// What `flags` (the value of [`flags_variable`]) say PDFium is compiled with
/// for `target`: the sysroot, on Linux, and nothing else. The recipe takes no
/// other flag, and none at all on another platform.
pub fn sysroot_flags(target: &str, flags: &str) -> Result<CFlags, String> {
    if !target.contains("-linux-") {
        return Ok(CFlags::default());
    }
    let flags = CFlags::parse(flags).map_err(|e| format!("{}: {e}", flags_variable(target)))?;
    Ok(CFlags { rest: String::new(), ..flags })
}

/// Where the library known by `identity` is built: a directory of its own,
/// beside the one the caller gives (`PDFIUM_BUNDLE_DIST_DIR`), or in cargo's
/// (`out`). No build ever replaces a library another one made.
pub fn dist_dir(named: Option<&Path>, out: &Path, identity: &Identity) -> PathBuf {
    let base = named.map_or_else(|| out.join("pdfium-dist"), Path::to_path_buf);
    let mut name = base.file_name().unwrap_or_default().to_os_string();
    name.push(format!("-{}", identity.short()));
    base.with_file_name(name)
}
