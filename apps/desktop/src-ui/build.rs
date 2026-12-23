// Leptos uses static literals in view! and const tool definitions. Generate a
// second UI at compile time so user documents and runtime data stay untouched.
use std::{env, fs, path::PathBuf};

fn main() {
    println!("cargo:rerun-if-changed=src");
    println!("cargo:rerun-if-changed=mn.tsv");
    let translations: Vec<_> = include_str!("mn.tsv")
        .lines()
        .map(|line| line.split_once('\t').expect("English and Mongolian columns"))
        .collect();
    let localize = |path: &str| {
        let mut code = fs::read_to_string(path)
            .unwrap()
            .replace("crate::components::", "crate::mn::components::");
        code = code.replace("else { \"s\" }", "else { \"\" }");
        for (en, mn) in &translations {
            code = code.replace(*en, *mn);
        }
        code
    };
    let mut output = format!("pub mod app {{\n{}\n}}\npub mod components {{\n", localize("src/app.rs"));
    for line in include_str!("src/components/mod.rs").lines() {
        if let Some(name) = line.strip_prefix("pub mod ").and_then(|s| s.strip_suffix(';')) {
            let code = localize(&format!("src/components/{name}.rs"));
            output.push_str(&format!("pub mod {name} {{\n{code}\n}}\n"));
        }
    }
    output.push_str("}\n");
    fs::write(PathBuf::from(env::var_os("OUT_DIR").unwrap()).join("mongolian.rs"), output).unwrap();
}
