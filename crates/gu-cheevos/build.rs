//! Compiles the hashing part of rcheevos (MIT): `rhash` and what it needs.

fn main() {
    let root = std::path::Path::new("rcheevos");
    let src = root.join("src");
    let mut b = cc::Build::new();
    b.include(root.join("include"))
        .include(&src)
        .warnings(false);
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
