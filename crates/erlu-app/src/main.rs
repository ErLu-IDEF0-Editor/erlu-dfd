#[cfg(target_arch = "wasm32")]
fn main() {
    erlu_app::link_web_exports();
}

#[cfg(not(target_arch = "wasm32"))]
fn main() -> Result<(), Box<dyn std::error::Error>> {
    erlu_app::native::run()
}
