//! Per-instance launch settings, saved as `<instance>/settings.json`.
use crate::error::CoreError;
use serde::{Deserialize, Serialize};
use std::{fs, path::Path};

#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct InstanceSettings {
    /// Maximum game memory in MB. `None` uses the launcher default.
    #[serde(default)] pub memory_mb: Option<u32>,
    /// Use this Java instead of the automatically chosen one.
    #[serde(default)] pub java_path: Option<String>,
    /// Extra JVM flags, separated by spaces (for example `-XX:+UseZGC`).
    #[serde(default)] pub jvm_args: String,
    #[serde(default)] pub width: Option<u32>,
    #[serde(default)] pub height: Option<u32>,
    #[serde(default)] pub fullscreen: bool,
}

impl InstanceSettings {
    /// Trims text fields and turns blank ones into `None`.
    pub fn normalized(mut self) -> Self {
        self.java_path = self.java_path.map(|p| p.trim().to_string()).filter(|p| !p.is_empty());
        self.jvm_args = self.jvm_args.split_whitespace().collect::<Vec<_>>().join(" ");
        self
    }

    pub fn validate(&self) -> Result<(), CoreError> {
        let bad = |m: &str| Err(CoreError::Launcher(m.to_string()));
        if let Some(m) = self.memory_mb { if !(512..=131_072).contains(&m) { return bad("Memory must be between 512 MB and 128 GB.") } }
        match (self.width, self.height) {
            (None, None) => {}
            (Some(w), Some(h)) if (200..=16_384).contains(&w) && (200..=16_384).contains(&h) => {}
            _ => return bad("Window size needs both a width and a height, each between 200 and 16384."),
        }
        if let Some(p) = &self.java_path {
            if !Path::new(p).is_file() { return bad("That Java path does not point to a file.") }
        }
        if self.jvm_args.len() > 2000 { return bad("JVM arguments are too long.") }
        if self.jvm_args.split_whitespace().any(|a| !a.starts_with('-')) {
            return bad("Every JVM argument must start with a dash, like -XX:+UseZGC.");
        }
        Ok(())
    }

    pub fn extra_jvm_args(&self) -> Vec<String> { self.jvm_args.split_whitespace().map(str::to_string).collect() }
}

pub fn load(inst_dir: &Path) -> InstanceSettings {
    fs::read(inst_dir.join("settings.json")).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default()
}

pub fn save(inst_dir: &Path, s: &InstanceSettings) -> Result<InstanceSettings, CoreError> {
    let s = s.clone().normalized();
    s.validate()?;
    let path = inst_dir.join("settings.json");
    let tmp = inst_dir.join("settings.json.tmp");
    fs::write(&tmp, serde_json::to_vec_pretty(&s)?)?;
    fs::rename(tmp, path)?;
    Ok(s)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn defaults_roundtrip_and_normalise() {
        let t = tempfile::tempdir().unwrap();
        assert_eq!(load(t.path()), InstanceSettings::default());
        let s = save(t.path(), &InstanceSettings { memory_mb: Some(6144), jvm_args: "  -XX:+UseZGC   -Dx=1 ".into(), java_path: Some("  ".into()), ..Default::default() }).unwrap();
        assert_eq!(s.jvm_args, "-XX:+UseZGC -Dx=1");
        assert_eq!(s.java_path, None);
        assert_eq!(load(t.path()), s);
        assert_eq!(s.extra_jvm_args(), vec!["-XX:+UseZGC", "-Dx=1"]);
    }
    #[test]
    fn rejects_bad_values() {
        let t = tempfile::tempdir().unwrap();
        for s in [
            InstanceSettings { memory_mb: Some(100), ..Default::default() },
            InstanceSettings { width: Some(800), ..Default::default() },
            InstanceSettings { width: Some(10), height: Some(10), ..Default::default() },
            InstanceSettings { java_path: Some("/definitely/not/here".into()), ..Default::default() },
            InstanceSettings { jvm_args: "-Xa net.evil.Main".into(), ..Default::default() },
        ] { assert!(save(t.path(), &s).is_err(), "{s:?}"); }
    }
}
