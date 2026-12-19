//! Tiny append-only launcher log at `<root>/logs/launcher.log` (rotated at 2 MB).
use std::{fs::{self, OpenOptions}, io::Write, path::Path, time::{SystemTime, UNIX_EPOCH}};

pub fn log(root: &Path, level: &str, msg: &str) {
    let dir = root.join("logs");
    if fs::create_dir_all(&dir).is_err() { return }
    let file = dir.join("launcher.log");
    if fs::metadata(&file).map(|m| m.len() > 2_000_000).unwrap_or(false) {
        let _ = fs::rename(&file, dir.join("launcher.old.log"));
    }
    if let Ok(mut f) = OpenOptions::new().create(true).append(true).open(&file) {
        let _ = writeln!(f, "{} [{}] {}", timestamp(), level, msg.replace('\n', " | "));
    }
}

pub fn timestamp() -> String {
    let secs = SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0) as i64;
    format_ts(secs)
}

pub fn format_ts(secs: i64) -> String {
    let (days, rem) = (secs.div_euclid(86_400), secs.rem_euclid(86_400));
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = yoe + era * 400 + if m <= 2 { 1 } else { 0 };
    format!("{y:04}-{m:02}-{d:02} {:02}:{:02}:{:02}Z", rem / 3600, rem % 3600 / 60, rem % 60)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn formats_known_timestamps() {
        assert_eq!(format_ts(0), "1970-01-01 00:00:00Z");
        assert_eq!(format_ts(1_766_102_400), "2025-12-19 00:00:00Z");
    }
    #[test]
    fn writes_a_log_line() {
        let t = tempfile::tempdir().unwrap();
        log(t.path(), "INFO", "hello\nworld");
        let s = fs::read_to_string(t.path().join("logs/launcher.log")).unwrap();
        assert!(s.contains("[INFO] hello | world"));
    }
}
