//! What decides whether a PDFium already built is used or built again.

#[path = "../build/recipe.rs"]
#[allow(dead_code)]
mod recipe;

use recipe::{dist_dir, named_sysroot, sysroot_digest, Recipe};
use std::path::{Path, PathBuf};

fn pinned() -> Recipe {
    Recipe::parse(include_str!("../pdfium-bundle.txt")).expect("the pinned recipe")
}

/// TEST0060: a build that names no sysroot keeps the identity its library has
/// had since recipe v1.14.0, on every platform, so moving to a recipe revision
/// that builds the same library starts no build and replaces none. The expected
/// values are written down, not computed: the macOS one is read from a library
/// built then.
#[test]
fn test0060_a_build_with_no_sysroot_keeps_the_library_it_has() {
    assert_ne!(pinned().tag, "v1.14.0", "the recipe that takes a sysroot is a later one");
    for (target, identity) in [
        ("aarch64-apple-darwin", "80fc70d06f42c78c"),
        ("x86_64-unknown-linux-gnu", "ae82297519ed763f"),
        ("x86_64-pc-windows-msvc", "796c0812947ffe9a"),
    ] {
        assert_eq!(pinned().identity(target, None), identity, "{target}");
    }
}

/// A sysroot at `name` under the test's own scratch, whose C library says it
/// is `release`.
fn sysroot(name: &str, release: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("pdfium-recipe-{}-{name}", std::process::id()));
    let include = dir.join("usr/include");
    std::fs::create_dir_all(include.join("bits")).unwrap();
    std::fs::write(include.join("features.h"), format!("#define __GLIBC_MINOR__ {release}\n")).unwrap();
    std::fs::write(include.join("bits/types.h"), "").unwrap();
    dir
}

/// TEST0061: a library built against a sysroot is known apart from one built
/// against the machine and from one built against another sysroot, in a
/// directory of its own beside the one the caller names, so neither is taken
/// for the other or replaces it. The same sysroot in another place is the same.
#[test]
fn test0061_a_sysroot_has_a_library_of_its_own() {
    const LINUX: &str = "x86_64-unknown-linux-gnu";
    let (old, new, moved) = (sysroot("old", "35"), sysroot("new", "43"), sysroot("moved", "35"));
    let known = |dir: &Path| pinned().identity(LINUX, Some(&sysroot_digest(dir).unwrap()));
    let machine = pinned().identity(LINUX, None);
    assert_ne!(known(&old), machine);
    assert_ne!(known(&old), known(&new));
    assert_eq!(known(&old), known(&moved));

    let named = Path::new("/build/pdfium/dist");
    let out = Path::new("/out");
    assert_eq!(dist_dir(Some(named), out, &machine, false), named);
    let own = dist_dir(Some(named), out, &known(&old), true);
    assert_eq!(own.parent(), named.parent());
    assert_ne!(own, named);
    assert_ne!(own, dist_dir(Some(named), out, &known(&new), true));
    for dir in [old, new, moved] {
        std::fs::remove_dir_all(dir).unwrap();
    }
}

/// TEST0062: a Linux build's sysroot is the one its C flags name, and one that
/// is not there stops the build, naming it and the variable. Flags that name
/// none, and another platform's, name no sysroot.
#[test]
fn test0062_the_c_flags_name_the_sysroot() {
    const LINUX: &str = "x86_64-unknown-linux-gnu";
    let dir = sysroot("named", "35");
    let path = dir.display().to_string();
    for flags in [format!("-O2 --sysroot={path}"), format!("--sysroot {path} -g"), format!("--sysroot=/other --sysroot={path}")] {
        assert_eq!(named_sysroot(LINUX, &flags), Ok(Some(dir.clone())), "{flags}");
    }
    assert_eq!(named_sysroot(LINUX, "-O2"), Ok(None));
    assert_eq!(named_sysroot(LINUX, ""), Ok(None));
    for target in ["aarch64-apple-darwin", "x86_64-apple-darwin", "x86_64-pc-windows-msvc", "x86_64-pc-windows-gnu"] {
        for flags in [format!("--sysroot={path}"), "--sysroot=/absent".to_string()] {
            assert_eq!(named_sysroot(target, &flags), Ok(None), "{target}: {flags}");
        }
    }
    std::fs::remove_dir_all(&dir).unwrap();
    for flags in [format!("--sysroot={path}"), "--sysroot".to_string(), "--sysroot=relative".to_string()] {
        let refused = named_sysroot(LINUX, &flags).expect_err(&flags);
        assert!(refused.contains("CFLAGS_x86_64_unknown_linux_gnu"), "{refused}");
    }
    assert!(named_sysroot(LINUX, &format!("--sysroot={path}")).unwrap_err().contains(&path));
}
