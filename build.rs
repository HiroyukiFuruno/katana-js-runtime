#[rustfmt::skip]
#[path = "vendor/private-v8/build.rs"]
mod private_v8_build;

#[path = "src/system/mod.rs"]
mod system;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    private_v8_build::configure()
}
