slint::include_modules!();

fn main() -> Result<(), slint::PlatformError> {
    Demo::new()?.run()
}
