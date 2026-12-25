//! What decides whether a PDFium already built or released is used, or built
//! again.

#[path = "../build/recipe.rs"]
#[allow(dead_code)]
mod recipe;

use bundle_archive::Pins;
use recipe::{dist_dir, sysroot_flags, Recipe};
use std::path::{Path, PathBuf};

const LINUX: &str = "x86_64-unknown-linux-gnu";

fn pinned() -> Recipe {
    Recipe::parse(include_str!("../pdfium-bundle.txt")).expect("the pinned recipe")
}

/// TEST0060: a library is known by the recipe revision that first builds it,
/// and not by the one that is run, so a revision that changes nothing in the
/// library starts no build. The expected text is written down, not computed.
#[test]
fn test0060_a_library_is_known_by_the_revision_that_first_builds_it() {
    let recipe = Recipe::parse("repo = https://example.invalid/r.git\ntag = v3\nlibrary = v2\n").unwrap();
    assert_eq!(
        recipe.identity("aarch64-apple-darwin", String::new()).text(),
        "format = 1\nlibrary = pdfium\nsource = https://example.invalid/r.git\nrecipe = v2\n\
         target = aarch64-apple-darwin\nmacos =\nflags =\nsysroot =\n"
    );
    let later = Recipe { tag: "v4".into(), ..recipe.clone() };
    assert_eq!(later.identity(LINUX, String::new()), recipe.identity(LINUX, String::new()));
    let changed = Recipe { library: "v4".into(), ..recipe.clone() };
    assert_ne!(changed.identity(LINUX, String::new()), recipe.identity(LINUX, String::new()));
}

/// A sysroot at `name` under the test's own scratch, whose C library says it
/// is `release`.
fn sysroot(name: &str, release: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("pdfium-recipe-{}-{name}", std::process::id()));
    let include = dir.join("usr/include");
    std::fs::create_dir_all(&include).unwrap();
    std::fs::write(include.join("features.h"), format!("#define __GLIBC_MINOR__ {release}\n")).unwrap();
    dir
}

/// TEST0061: a library built from source is in a directory of its own beside
/// the one the caller names, whatever it was compiled against, so no build
/// replaces a library another one made.
#[test]
fn test0061_no_build_replaces_another_library() {
    let (old, new) = (sysroot("old", "35"), sysroot("new", "43"));
    let against = |dir: &Path| {
        let flags = sysroot_flags(LINUX, &format!("--sysroot={}", dir.display())).unwrap();
        pinned().identity(LINUX, flags.sysroot_digest().unwrap())
    };
    let named = Path::new("/build/pdfium/dist");
    let mut places = vec![named.to_path_buf()];
    for identity in [pinned().identity(LINUX, String::new()), against(&old), against(&new)] {
        let place = dist_dir(Some(named), Path::new("/out"), &identity);
        assert_eq!(place.parent(), named.parent());
        assert!(!places.contains(&place), "{place:?} is another library's");
        places.push(place);
    }
    let own = dist_dir(None, Path::new("/out"), &against(&old));
    assert_eq!(own.parent(), Some(Path::new("/out")));
    for dir in [old, new] {
        std::fs::remove_dir_all(dir).unwrap();
    }
}

/// TEST0062: a Linux build's sysroot is the one its C flags name, and one that
/// is not there stops the build, naming it and the variable. Flags that name
/// none, and another platform's, name no sysroot.
#[test]
fn test0062_the_c_flags_name_the_sysroot() {
    let dir = sysroot("named", "35");
    let path = dir.display().to_string();
    let named = |target: &str, flags: &str| sysroot_flags(target, flags).map(|flags| flags.sysroot);
    for flags in [format!("-O2 --sysroot={path}"), format!("--sysroot {path} -g"), format!("--sysroot=/other --sysroot={path}")] {
        assert_eq!(named(LINUX, &flags), Ok(Some(dir.clone())), "{flags}");
    }
    assert_eq!(named(LINUX, "-O2"), Ok(None));
    for target in ["aarch64-apple-darwin", "x86_64-apple-darwin", "x86_64-pc-windows-msvc", "x86_64-pc-windows-gnu"] {
        assert_eq!(named(target, "--sysroot=/absent"), Ok(None), "{target}");
    }
    std::fs::remove_dir_all(&dir).unwrap();
    for flags in [format!("--sysroot={path}"), "--sysroot".to_string(), "--sysroot=relative".to_string()] {
        let refused = named(LINUX, &flags).expect_err(&flags);
        assert!(refused.contains("CFLAGS_x86_64_unknown_linux_gnu"), "{refused}");
    }
}

/// TEST0063: the archives this version pins can be read.
#[test]
fn test0063_the_pinned_archives_can_be_read() {
    Pins::parse(include_str!("../archives.txt")).unwrap();
}
