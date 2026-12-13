use crate::model::{Config, Settings};
use std::path::{Path, PathBuf};

pub fn file(dir: &Path) -> PathBuf {
    dir.join("config.json")
}

pub fn load(dir: &Path) -> Config {
    let mut cfg: Config = std::fs::read(file(dir))
        .ok()
        .and_then(|b| serde_json::from_slice(b.strip_prefix(&[0xEF, 0xBB, 0xBF][..]).unwrap_or(&b)).ok())
        .unwrap_or_default();
    normalize(&mut cfg);
    cfg
}

pub fn save(dir: &Path, cfg: &Config) {
    let _ = std::fs::create_dir_all(dir);
    if let Ok(json) = serde_json::to_vec_pretty(cfg) {
        let _ = std::fs::write(file(dir), json);
    }
}

pub fn normalize(cfg: &mut Config) {
    if !matches!(cfg.theme.as_str(), "system" | "dark" | "light") {
        cfg.theme = "system".into();
    }
    if !matches!(cfg.lang.as_str(), "auto" | "tr" | "en") {
        cfg.lang = "auto".into();
    }
    cfg.refresh_secs = if cfg.refresh_secs <= 15 { 15 } else { 30 };
}

pub fn settings(cfg: &Config) -> Settings {
    Settings {
        theme: cfg.theme.clone(),
        lang: cfg.lang.clone(),
        auto_refresh: cfg.auto_refresh,
        refresh_secs: cfg.refresh_secs,
        show_tokens: cfg.show_tokens,
    }
}

pub fn apply(cfg: &mut Config, s: Settings) {
    cfg.theme = s.theme;
    cfg.lang = s.lang;
    cfg.auto_refresh = s.auto_refresh;
    cfg.refresh_secs = s.refresh_secs;
    cfg.show_tokens = s.show_tokens;
    normalize(cfg);
}
