fn main() {
    println!("cargo::rerun-if-changed=build.rs");
    match pho_i18n_build::Catalogs::new("pho-typeset").app_dir("i18n").write("pho_i18n.rs") {
        Ok(_) => {}
        Err(error) => println!("cargo::error={error}"),
    }
}
