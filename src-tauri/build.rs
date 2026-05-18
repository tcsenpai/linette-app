fn main() {
    let env_path = std::path::Path::new("../.env");
    if env_path.exists() {
        if let Ok(content) = std::fs::read_to_string(env_path) {
            for line in content.lines() {
                let line = line.trim();
                if line.is_empty() || line.starts_with('#') {
                    continue;
                }
                if let Some((k, v)) = line.split_once('=') {
                    println!("cargo:rustc-env={}={}", k.trim(), v.trim());
                }
            }
        }
        println!("cargo:rerun-if-changed=../.env");
    }
    tauri_build::build();
}
