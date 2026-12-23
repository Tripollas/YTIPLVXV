// FUN FUN v0.1 — genera el código del protocolo compartido (protocol/fun.proto)
// con prost-build. Requiere el binario `protoc` instalado en el sistema.
use prost_build::Config;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let out_dir = std::env::var("OUT_DIR")?;
    let generated = std::path::Path::new(&out_dir).join("funfun.v1.rs");

    // Regenerar solo si el proto cambia.
    println!("cargo:rerun-if-changed=../protocol/fun.proto");

    let mut cfg = Config::new();
    cfg.out_dir(std::path::Path::new(&out_dir));
    cfg.compile_protos(&["../protocol/fun.proto"], &["../protocol"])?;

    let _ = generated; // prost escribe funfun.v1.rs en OUT_DIR
    Ok(())
}
