//! Compiles the hashing part of rcheevos (MIT): `rhash` and what it needs.

fn main() {
    let root = std::path::Path::new("rcheevos");
    let src = root.join("src");
    // An empty submodule compiles nothing here and fails much later, at the link, on undefined
    // `rc_hash_*` symbols that do not say why.
    assert!(
        src.join("rhash/hash.c").exists(),
        "crates/gu-cheevos/rcheevos is empty: run `git submodule update --init` (a new worktree \
         or clone does not fetch submodules)"
    );
    let mut b = cc::Build::new();
    b.include(root.join("include"))
        .include(&src)
        .warnings(false)
        // rcheevos is C99. cc picks clang on macOS (and MSVC on Windows, which ignores this
        // flag); GNU C99 keeps the BSD/POSIX declarations the sources use.
        .flag_if_supported("-std=gnu99");
    for f in [
        "rhash/hash.c",
        "rhash/hash_disc.c",
        "rhash/hash_encrypted.c",
        "rhash/hash_rom.c",
        "rhash/hash_zip.c",
        "rhash/cdreader.c",
        "rhash/md5.c",
        "rhash/aes.c",
        "rc_compat.c",
        "rc_util.c",
    ] {
        let p = src.join(f);
        if p.exists() {
            b.file(&p);
            println!("cargo:rerun-if-changed={}", p.display());
        }
    }
    println!("cargo:rerun-if-changed={}", root.join("include").display());
    b.compile("rcheevos_hash");
}
