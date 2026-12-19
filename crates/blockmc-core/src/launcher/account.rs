//! Offline account: the player just types a name. The UUID is the same one a
//! vanilla offline-mode server derives from that name, so worlds keep their data.
use crate::error::CoreError;
use md5::{Digest, Md5};
use serde::{Deserialize, Serialize};
use std::{fs, path::Path};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Account { pub username: String, pub uuid: String }

pub fn validate_name(name: &str) -> Result<String, CoreError> {
    let n = name.trim();
    if (3..=16).contains(&n.len()) && n.chars().all(|c| c.is_ascii_alphanumeric() || c == '_') { Ok(n.to_string()) }
    else { Err(CoreError::InvalidUsername) }
}

pub fn offline_uuid(name: &str) -> String {
    let mut b: [u8; 16] = Md5::digest(format!("OfflinePlayer:{name}").as_bytes()).into();
    b[6] = (b[6] & 0x0f) | 0x30;
    b[8] = (b[8] & 0x3f) | 0x80;
    let h: String = b.iter().map(|x| format!("{x:02x}")).collect();
    format!("{}-{}-{}-{}-{}", &h[0..8], &h[8..12], &h[12..16], &h[16..20], &h[20..32])
}

fn file(root: &Path) -> std::path::PathBuf { root.join("account.json") }

pub fn load(root: &Path) -> Option<Account> {
    let a: Account = serde_json::from_slice(&fs::read(file(root)).ok()?).ok()?;
    validate_name(&a.username).ok()?;
    Some(Account { uuid: offline_uuid(&a.username), username: a.username })
}

pub fn login(root: &Path, name: &str) -> Result<Account, CoreError> {
    let username = validate_name(name)?;
    let acc = Account { uuid: offline_uuid(&username), username };
    fs::create_dir_all(root)?;
    fs::write(file(root), serde_json::to_vec_pretty(&acc)?)?;
    Ok(acc)
}

pub fn logout(root: &Path) -> Result<(), CoreError> {
    match fs::remove_file(file(root)) { Ok(()) => Ok(()), Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(()), Err(e) => Err(e.into()) }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn offline_uuid_matches_vanilla() {
        assert_eq!(offline_uuid("Notch"), "b50ad385-829d-3141-a216-7e7d7539ba7f");
    }
    #[test]
    fn validates_names() {
        assert!(validate_name(" Steve_1 ").is_ok());
        for bad in ["", "ab", "has space", "waytoolongusername1", "emoji😀x", "a/b"] { assert!(validate_name(bad).is_err(), "{bad}"); }
    }
    #[test]
    fn login_roundtrip() {
        let t = tempfile::tempdir().unwrap();
        assert!(load(t.path()).is_none());
        let a = login(t.path(), "Alex").unwrap();
        assert_eq!(load(t.path()), Some(a));
        logout(t.path()).unwrap();
        assert!(load(t.path()).is_none());
    }
}
