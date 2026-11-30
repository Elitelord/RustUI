//! Compiles the `.slint` UI into Rust. The entry file imports the rest.

fn main() {
    slint_build::compile("ui/app.slint").expect("compile ui/app.slint");
}
