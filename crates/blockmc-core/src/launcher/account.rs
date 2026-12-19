//! Offline accounts: the player just types a name. The UUID is the same one a
//! vanilla offline-mode server derives from that name, so worlds keep their data.
//! Several accounts can be saved; one is active.
use crate::error::CoreError;
use md5::{Digest, Md5};
use serde::{Deserialize, Serialize};
use std::{fs, path::Path};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Account { pub username: String, pub uuid: String }

#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct AccountList { pub active: Option<String>, pub accounts: Vec<Account> }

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

fn make(name: &str) -> Account { Account { uuid: offline_uuid(name), username: name.to_string() } }

/// Reads the saved list. Understands the older single-account `account.json` too.
pub fn list(root: &Path) -> AccountList {
    let mut l: AccountList = fs::read(root.join("accounts.json")).ok()
        .and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default();
    if l.accounts.is_empty() {
        if let Some(old) = fs::read(root.join("account.json")).ok().and_then(|b| serde_json::from_slice::<Account>(&b).ok()) {
            if validate_name(&old.username).is_ok() { l = AccountList { active: Some(old.username.clone()), accounts: vec![make(&old.username)] }; }
        }
    }
    // Names are the source of truth; UUIDs are always recomputed.
    l.accounts = l.accounts.into_iter().filter(|a| validate_name(&a.username).is_ok()).map(|a| make(&a.username)).collect();
    if !l.active.as_ref().is_some_and(|a| l.accounts.iter().any(|x| &x.username == a)) { l.active = l.accounts.first().map(|a| a.username.clone()); }
    l
}

fn save(root: &Path, l: &AccountList) -> Result<(), CoreError> {
    fs::create_dir_all(root)?;
    let tmp = root.join("accounts.json.tmp");
    fs::write(&tmp, serde_json::to_vec_pretty(l)?)?;
    fs::rename(tmp, root.join("accounts.json"))?;
    let _ = fs::remove_file(root.join("account.json"));
    Ok(())
}

/// The account that is used when launching.
pub fn load(root: &Path) -> Option<Account> {
    let l = list(root);
    l.accounts.into_iter().find(|a| Some(&a.username) == l.active.as_ref())
}

/// Adds the account if needed and makes it the active one.
pub fn login(root: &Path, name: &str) -> Result<Account, CoreError> {
    let username = validate_name(name)?;
    let mut l = list(root);
    if !l.accounts.iter().any(|a| a.username == username) { l.accounts.push(make(&username)); }
    l.active = Some(username.clone());
    save(root, &l)?;
    Ok(make(&username))
}

pub fn switch(root: &Path, name: &str) -> Result<Account, CoreError> {
    let mut l = list(root);
    let a = l.accounts.iter().find(|a| a.username == name).cloned().ok_or(CoreError::NotFound)?;
    l.active = Some(a.username.clone());
    save(root, &l)?;
    Ok(a)
}

/// Removes one account. The next remaining account becomes active.
pub fn remove(root: &Path, name: &str) -> Result<(), CoreError> {
    let mut l = list(root);
    l.accounts.retain(|a| a.username != name);
    l.active = if l.active.as_deref() == Some(name) { l.accounts.first().map(|a| a.username.clone()) } else { l.active };
    save(root, &l)
}

/// Logs out of the active account.
pub fn logout(root: &Path) -> Result<(), CoreError> {
    match list(root).active { Some(a) => remove(root, &a), None => Ok(()) }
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
    fn several_accounts_switch_and_remove() {
        let t = tempfile::tempdir().unwrap();
        assert!(load(t.path()).is_none());
        let a = login(t.path(), "Alex").unwrap();
        assert_eq!(load(t.path()), Some(a));
        login(t.path(), "Steve").unwrap();
        login(t.path(), "Alex").unwrap(); // existing: no duplicate
        assert_eq!(list(t.path()).accounts.len(), 2);
        assert_eq!(load(t.path()).unwrap().username, "Alex");
        switch(t.path(), "Steve").unwrap();
        assert_eq!(load(t.path()).unwrap().username, "Steve");
        assert!(matches!(switch(t.path(), "Nobody"), Err(CoreError::NotFound)));
        logout(t.path()).unwrap(); // removes Steve, Alex takes over
        assert_eq!(load(t.path()).unwrap().username, "Alex");
        logout(t.path()).unwrap();
        assert!(load(t.path()).is_none());
    }
    #[test]
    fn reads_the_old_single_account_file() {
        let t = tempfile::tempdir().unwrap();
        fs::write(t.path().join("account.json"), r#"{"username":"Old_Timer","uuid":"x"}"#).unwrap();
        let a = load(t.path()).unwrap();
        assert_eq!(a.username, "Old_Timer");
        assert_eq!(a.uuid, offline_uuid("Old_Timer"));
    }
}
