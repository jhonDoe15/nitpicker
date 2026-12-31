fn main() {
    let sources = std::path::Path::new("src");
    let mut build = cc::Build::new();
    build.std("c11").include(sources);
    #[cfg(target_env = "msvc")]
    build.flag("-utf-8");
    let parser = sources.join("parser.c");
    build.file(&parser);
    println!("cargo:rerun-if-changed={}", parser.display());
    build.compile("tree-sitter-java");
}
