//! authlib-injector / Yggdrasil support for Ely.by and other custom
//! authentication servers.
//!
//! The launcher implements the Yggdrasil login/validate/refresh flow and adds
//! authlib-injector as a Java agent at launch time so the game itself talks to
//! the chosen authentication server (skins, capes, online-mode servers).
use crate::error::CoreError;
use base64::{engine::general_purpose::STANDARD as B64, Engine as _};
use reqwest::{Client, Response, Url};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::{
    fs,
    path::{Path, PathBuf},
};
use uuid::Uuid;

const UA: &str = concat!("blockmc/", env!("CARGO_PKG_VERSION"), " (github.com/itsardazorlu-a11y/BlockMc)");
/// Canonical API root used for Ely.by accounts (also resolved through https://ely.by's ALI header).
pub const ELYS_API_ROOT: &str = "https://account.ely.by/api/authlib-injector";
pub const ELYS_DISCOVERY_URL: &str = "https://ely.by";
const INJECTOR_LATEST_URL: &str = "https://authlib-injector.yushi.moe/artifact/latest.json";
const INJECTOR_HOST: &str = "authlib-injector.yushi.moe";

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ServerInfo {
    /// API root, without a trailing slash.
    pub api_root: String,
    pub name: String,
    /// Base64 of the raw metadata JSON, for `-Dauthlibinjector.yggdrasil.prefetched`.
    pub metadata_b64: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Session {
    pub username: String,
    pub uuid: String,
    pub access_token: String,
    pub client_token: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Credentials {
    Valid,
    Refreshed(Session),
}

#[derive(Deserialize, Clone)]
struct Profile {
    #[serde(default)]
    id: String,
    #[serde(default)]
    name: String,
}

#[derive(Deserialize)]
struct AuthResponse {
    #[serde(rename = "accessToken", default)]
    access_token: String,
    #[serde(rename = "clientToken", default)]
    client_token: Option<String>,
    #[serde(rename = "selectedProfile", default)]
    selected_profile: Option<Profile>,
    #[serde(rename = "availableProfiles", default)]
    available_profiles: Vec<Profile>,
}

#[derive(Deserialize)]
struct InjectorLatest {
    download_url: String,
    checksums: InjectorChecksums,
}

#[derive(Deserialize)]
struct InjectorChecksums {
    sha256: String,
}

fn client() -> Result<Client, CoreError> {
    Ok(Client::builder().user_agent(UA).build()?)
}

fn endpoint(api_root: &str, path: &str) -> String {
    format!("{}/{}", api_root.trim_end_matches('/'), path.trim_start_matches('/'))
}

async fn read_error(resp: Response) -> CoreError {
    let status = resp.status();
    let text = resp.text().await.unwrap_or_default();
    if let Ok(v) = serde_json::from_str::<Value>(&text) {
        if let Some(msg) = v.get("errorMessage").and_then(Value::as_str).or_else(|| v.get("error").and_then(Value::as_str)) {
            let mut msg = msg.to_string();
            if msg.to_ascii_lowercase().contains("two factor") {
                msg.push_str(" Enter your password as password:code (for example secret:123456).");
            }
            return CoreError::AuthFailed(msg);
        }
    }
    CoreError::AuthFailed(format!("Authentication server returned HTTP {status}."))
}

fn parse_profile(p: Option<&Profile>, available: &[Profile]) -> Option<Profile> {
    if let Some(p) = p.filter(|p| !p.id.is_empty()) { return Some(p.clone()); }
    // Some Yggdrasil servers leave selectedProfile empty. Pick the only/first profile
    // and let the refresh call below bind it to the token.
    available.iter().find(|p| !p.id.is_empty()).cloned()
}

/// Resolves a user-supplied server address to its API root, following the
/// authlib-injector API Location Indication (ALI) header, and fetches its metadata.
pub async fn resolve_server(input: &str) -> Result<ServerInfo, CoreError> {
    let text = input.trim();
    if text.is_empty() {
        return Err(CoreError::AuthFailed("Enter the authentication server address.".into()));
    }
    let raw = if text.contains("://") { text.to_string() } else { format!("https://{text}") };
    let mut url = Url::parse(&raw).map_err(|_| CoreError::AuthFailed("That is not a valid URL.".into()))?;
    if url.scheme() != "https" {
        return Err(CoreError::AuthFailed("Authentication servers must use https://.".into()));
    }
    let http = client()?;
    for _ in 0..4 {
        let resp = http.get(url.clone()).send().await?;
        let status = resp.status();
        let ali = resp.headers().get("x-authlib-injector-api-location").and_then(|v| v.to_str().ok()).map(str::to_string);
        if let Some(ali) = ali {
            if let Ok(next) = url.join(ali.trim()) {
                if next != url {
                    if next.scheme() != "https" {
                        return Err(CoreError::AuthFailed("The authentication server pointed to a non-https address.".into()));
                    }
                    url = next;
                    continue;
                }
            }
        }
        if !status.is_success() {
            return Err(read_error(resp).await);
        }
        let bytes = resp.bytes().await?;
        let meta: Value = serde_json::from_slice(&bytes).map_err(|_| {
            CoreError::AuthFailed("That URL is not an authlib-injector server (no metadata found).".into())
        })?;
        if meta.get("meta").is_none() && meta.get("skinDomains").is_none() && meta.get("signaturePublickey").is_none() {
            return Err(CoreError::AuthFailed("That URL is not an authlib-injector server (no metadata found).".into()));
        }
        let name = meta
            .pointer("/meta/serverName")
            .and_then(Value::as_str)
            .filter(|s| !s.trim().is_empty())
            .map(str::to_string)
            .unwrap_or_else(|| url.host_str().unwrap_or("authlib server").to_string());
        let api_root = url.as_str().trim_end_matches('/').to_string();
        return Ok(ServerInfo { api_root, name, metadata_b64: B64.encode(&bytes) });
    }
    Err(CoreError::AuthFailed("The authentication server redirected too many times.".into()))
}

/// Yggdrasil login. Returns the profile and tokens.
pub async fn authenticate(api_root: &str, username: &str, password: &str) -> Result<Session, CoreError> {
    let http = client()?;
    let generated_client = Uuid::new_v4().to_string();
    let resp = http
        .post(endpoint(api_root, "/authserver/authenticate"))
        .json(&json!({
            "agent": { "name": "Minecraft", "version": 1 },
            "username": username,
            "password": password,
            "clientToken": generated_client,
            "requestUser": true,
        }))
        .send()
        .await?;
    if !resp.status().is_success() {
        return Err(read_error(resp).await);
    }
    let data: AuthResponse = resp.json().await?;
    if data.access_token.is_empty() {
        return Err(CoreError::AuthFailed("The server did not return an access token.".into()));
    }
    let profile = parse_profile(data.selected_profile.as_ref(), &data.available_profiles)
        .ok_or_else(|| CoreError::AuthFailed("This account has no Minecraft profile.".into()))?;
    let client_token = data.client_token.filter(|t| !t.is_empty()).unwrap_or(generated_client);
    let mut session = Session {
        username: profile.name.clone(),
        uuid: profile.id.clone(),
        access_token: data.access_token,
        client_token,
    };
    // If the server did not select a profile, bind the chosen one with refresh.
    if data.selected_profile.as_ref().filter(|p| !p.id.is_empty()).is_none() {
        session = refresh(api_root, &session.access_token, &session.client_token, Some(&profile.id)).await?;
        if session.uuid.is_empty() { session.uuid = profile.id; }
        if session.username.is_empty() { session.username = profile.name; }
    }
    if session.uuid.is_empty() || session.username.is_empty() {
        return Err(CoreError::AuthFailed("The server did not return a player profile.".into()));
    }
    Ok(session)
}

async fn refresh(api_root: &str, access_token: &str, client_token: &str, selected_profile: Option<&str>) -> Result<Session, CoreError> {
    let http = client()?;
    let mut body = json!({
        "accessToken": access_token,
        "clientToken": client_token,
        "requestUser": true,
    });
    if let Some(id) = selected_profile {
        body["selectedProfile"] = json!({ "id": id });
    }
    let resp = http.post(endpoint(api_root, "/authserver/refresh")).json(&body).send().await?;
    if !resp.status().is_success() {
        return Err(read_error(resp).await);
    }
    let data: AuthResponse = resp.json().await?;
    if data.access_token.is_empty() {
        return Err(CoreError::AuthFailed("The server did not return a refreshed access token.".into()));
    }
    let profile = data.selected_profile.clone();
    Ok(Session {
        username: profile.as_ref().map(|p| p.name.clone()).unwrap_or_default(),
        uuid: profile.as_ref().map(|p| p.id.clone()).unwrap_or_default(),
        access_token: data.access_token,
        client_token: data.client_token.filter(|t| !t.is_empty()).unwrap_or_else(|| client_token.to_string()),
    })
}

/// Validates the stored token; if it is expired, refreshes it.
pub async fn verify_or_refresh(api_root: &str, access_token: &str, client_token: &str) -> Result<Credentials, CoreError> {
    if access_token.is_empty() {
        return Err(CoreError::AuthFailed("This account has no saved session. Log in again.".into()));
    }
    let http = client()?;
    let resp = http
        .post(endpoint(api_root, "/authserver/validate"))
        .json(&json!({ "accessToken": access_token, "clientToken": client_token }))
        .send()
        .await?;
    if resp.status().is_success() {
        return Ok(Credentials::Valid);
    }
    // 400/401/403 (or anything else) means the token is not usable; try refresh.
    let refreshed = refresh(api_root, access_token, client_token, None).await
        .map_err(|e| CoreError::AuthFailed(format!("Your session has expired ({e}). Log in again.")))?;
    Ok(Credentials::Refreshed(refreshed))
}

fn valid_jar(path: &Path) -> bool {
    fs::metadata(path).map(|m| m.len() > 10_000).unwrap_or(false) && fs::read(path).map(|b| b.starts_with(b"PK")).unwrap_or(false)
}

/// Downloads and caches the official authlib-injector jar, verifying its SHA-256.
pub async fn ensure_injector(root: &Path) -> Result<PathBuf, CoreError> {
    let dest = root.join("authlib-injector.jar");
    if valid_jar(&dest) {
        return Ok(dest);
    }
    let http = client()?;
    let latest: InjectorLatest = http
        .get(INJECTOR_LATEST_URL)
        .send()
        .await?
        .error_for_status()?
        .json()
        .await?;
    let url = Url::parse(&latest.download_url).map_err(|_| CoreError::AuthFailed("Invalid authlib-injector download URL.".into()))?;
    if url.scheme() != "https" || url.host_str() != Some(INJECTOR_HOST) {
        return Err(CoreError::AuthFailed("The authlib-injector download address is not trusted.".into()));
    }
    let bytes = http.get(url).send().await?.error_for_status()?.bytes().await?;
    let digest: String = Sha256::digest(&bytes).iter().map(|b| format!("{b:02x}")).collect();
    if !digest.eq_ignore_ascii_case(&latest.checksums.sha256) || !bytes.starts_with(b"PK") {
        return Err(CoreError::AuthFailed("The downloaded authlib-injector failed its checksum.".into()));
    }
    fs::create_dir_all(root)?;
    let tmp = root.join("authlib-injector.jar.tmp");
    fs::write(&tmp, &bytes)?;
    let _ = fs::remove_file(&dest);
    fs::rename(&tmp, &dest)?;
    Ok(dest)
}