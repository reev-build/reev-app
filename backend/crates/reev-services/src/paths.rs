use std::path::PathBuf;
/// Data base dir: ZCODE_DATA_BASE_DIR, else HOME (ZCODE_DESKTOP_HOME_DIR/HOME/USERPROFILE for settings).
pub fn home_dir() -> PathBuf {
    for k in ["ZCODE_DESKTOP_HOME_DIR", "HOME", "USERPROFILE"] {
        if let Ok(v) = std::env::var(k) {
            if !v.trim().is_empty() {
                return PathBuf::from(v.trim());
            }
        }
    }
    PathBuf::from(".")
}
pub fn data_base_dir() -> PathBuf {
    match std::env::var("ZCODE_DATA_BASE_DIR") {
        Ok(v) if !v.trim().is_empty() => PathBuf::from(v.trim()),
        _ => home_dir(),
    }
}
/// `{base}/.zcode/v2`
pub fn app_config_dir(base: &std::path::Path) -> PathBuf {
    base.join(".zcode").join("v2")
}
pub fn credentials_file(base: &std::path::Path) -> PathBuf {
    app_config_dir(base).join("credentials.json")
}
pub fn settings_file(base: &std::path::Path) -> PathBuf {
    app_config_dir(base).join("setting.json")
}
pub fn personal_provider_file(base: &std::path::Path) -> PathBuf {
    app_config_dir(base).join("provider_config.json")
}
