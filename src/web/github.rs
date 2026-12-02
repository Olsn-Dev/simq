//! GitHub's REST and GraphQL APIs from the browser, with `fetch`.
//!
//! The same requests as the desktop app's `GithubRemote`, but asynchronous.
//! Everything that comes back is untrusted in the same way: paths are checked
//! by the caller and sizes are limited.

use std::cell::Cell;

use serde::Deserialize;
use wasm_bindgen::{JsCast, JsValue};
use wasm_bindgen_futures::JsFuture;

use crate::blobs;
use crate::github::{
    base64_encode, encode, file_bucket, safe_path, AssetInfo, GithubConfig, Listing, ReleaseInfo,
    RemoteError, RemoteFile, RepoInfo, TreeResponse,
};
use crate::i18n::t;
use crate::ops::MAX_FILE_BYTES;

/// GitHub's API. A test build can point it elsewhere with `SIMQ_API_BASE` at
/// build time. Never from the page's address: a link could otherwise send the
/// team key to someone else's server.
pub fn api_base() -> &'static str {
    option_env!("SIMQ_API_BASE").unwrap_or("https://api.github.com")
}

/// A finished HTTP response.
struct Reply {
    status: u16,
    etag: Option<String>,
    rate_limited: bool,
    body: Vec<u8>,
}

impl Reply {
    fn text(&self) -> String {
        String::from_utf8_lossy(&self.body).into_owned()
    }

    fn json<T: serde::de::DeserializeOwned>(&self) -> Result<T, RemoteError> {
        serde_json::from_slice(&self.body).map_err(|e| RemoteError::Other(e.to_string()))
    }
}

fn js_text(value: JsValue) -> String {
    value
        .as_string()
        .or_else(|| {
            value
                .dyn_ref::<js_sys::Error>()
                .map(|e| String::from(e.message()))
        })
        .unwrap_or_else(|| format!("{value:?}"))
}

/// The same mapping as the desktop app's `classify`.
fn classify(reply: &Reply) -> RemoteError {
    match reply.status {
        429 => RemoteError::Other(
            t("för många anrop just nu", "too many requests right now").to_string(),
        ),
        403 if reply.rate_limited => RemoteError::Other(
            t("för många anrop just nu", "too many requests right now").to_string(),
        ),
        401 | 403 => RemoteError::Denied,
        404 => RemoteError::NotFound,
        409 => RemoteError::Conflict,
        422 => RemoteError::Exists,
        code => RemoteError::Other(format!("HTTP {code}")),
    }
}

/// The body of a request.
enum Body {
    None,
    Json(String),
}

async fn fetch(
    method: &str,
    url: &str,
    token: Option<&str>,
    accept: &str,
    etag: Option<&str>,
    body: Body,
) -> Result<Reply, RemoteError> {
    let init = web_sys::RequestInit::new();
    init.set_method(method);
    init.set_mode(web_sys::RequestMode::Cors);
    let headers = web_sys::Headers::new().map_err(|e| RemoteError::Other(js_text(e)))?;
    let set = |name: &str, value: &str| {
        headers
            .set(name, value)
            .map_err(|e| RemoteError::Other(js_text(e)))
    };
    if let Some(token) = token {
        set("Authorization", &format!("Bearer {token}"))?;
    }
    set("Accept", accept)?;
    set("X-GitHub-Api-Version", "2022-11-28")?;
    if let Some(etag) = etag {
        set("If-None-Match", etag)?;
    }
    match body {
        Body::None => {}
        Body::Json(text) => {
            set("Content-Type", "application/json")?;
            init.set_body(&JsValue::from_str(&text));
        }
    }
    init.set_headers(&headers);
    let request = web_sys::Request::new_with_str_and_init(url, &init)
        .map_err(|e| RemoteError::Other(js_text(e)))?;
    let window = web_sys::window().ok_or_else(|| RemoteError::Other("no window".into()))?;
    // A rejected fetch means no network (or a request the browser refused).
    let response: web_sys::Response = JsFuture::from(window.fetch_with_request(&request))
        .await
        .map_err(|e| RemoteError::Offline(js_text(e)))?
        .dyn_into()
        .map_err(|e| RemoteError::Other(js_text(e)))?;
    let header = |name: &str| response.headers().get(name).ok().flatten();
    let status = response.status();
    let etag = header("etag");
    let rate_limited = header("x-ratelimit-remaining").as_deref() == Some("0");
    let buffer = JsFuture::from(
        response
            .array_buffer()
            .map_err(|e| RemoteError::Other(js_text(e)))?,
    )
    .await
    .map_err(|e| RemoteError::Offline(js_text(e)))?;
    Ok(Reply {
        status,
        etag,
        rate_limited,
        body: js_sys::Uint8Array::new(&buffer).to_vec(),
    })
}

/// One request for the door (`crate::door::store`): (status, body).
pub(crate) async fn send(
    method: &str,
    url: &str,
    token: Option<&str>,
    accept: &str,
    body: Option<String>,
) -> Result<(u16, Vec<u8>), RemoteError> {
    let body = match body {
        Some(text) => Body::Json(text),
        None => Body::None,
    };
    let reply = fetch(method, url, token, accept, None, body).await?;
    Ok((reply.status, reply.body))
}

fn ok(reply: Reply) -> Result<Reply, RemoteError> {
    if (200..300).contains(&reply.status) {
        Ok(reply)
    } else {
        Err(classify(&reply))
    }
}

/// Checks that the key can reach the repository and may write. Returns the
/// repository's default branch.
pub async fn check(repo: &str, token: &str) -> Result<String, RemoteError> {
    let url = format!("{}/repos/{repo}", api_base());
    let reply = ok(fetch(
        "GET",
        &url,
        Some(token),
        "application/vnd.github+json",
        None,
        Body::None,
    )
    .await?)?;
    let info: RepoInfo = reply.json()?;
    if info.permissions.as_ref().is_some_and(|p| !p.push) {
        return Err(RemoteError::Other(
            t(
                "teamnyckeln får bara läsa, inte skriva",
                "the team key can only read, not write",
            )
            .to_string(),
        ));
    }
    Ok(info.default_branch)
}

pub struct WebGithub {
    base: String,
    repo: String,
    token: String,
    branch: String,
    /// GitHub says when a key expires only to programs, not to web pages
    /// (the header is not exposed to them), so this usually stays empty.
    pub token_expires_ms: Cell<Option<u64>>,
}

#[derive(Deserialize)]
struct GraphqlReply {
    #[serde(default)]
    data: Option<GraphqlData>,
}

#[derive(Deserialize)]
struct GraphqlData {
    repository: Option<serde_json::Map<String, serde_json::Value>>,
}

impl WebGithub {
    pub fn new(config: &GithubConfig) -> Self {
        Self::with_base(api_base(), config)
    }

    pub fn with_base(base: &str, config: &GithubConfig) -> Self {
        WebGithub {
            base: base.trim_end_matches('/').to_string(),
            repo: config.repo.clone(),
            token: config.token.clone(),
            branch: config.branch.clone(),
            token_expires_ms: Cell::new(None),
        }
    }

    async fn get(&self, url: &str, accept: &str) -> Result<Reply, RemoteError> {
        fetch("GET", url, Some(&self.token), accept, None, Body::None).await
    }

    /// The paths of all files in the repository, unless nothing has changed since `etag`.
    pub async fn list(&self, etag: Option<&str>) -> Result<Listing, RemoteError> {
        let url = format!(
            "{}/repos/{}/git/trees/{}?recursive=1",
            self.base,
            self.repo,
            encode(&self.branch)
        );
        let reply = fetch(
            "GET",
            &url,
            Some(&self.token),
            "application/vnd.github+json",
            etag,
            Body::None,
        )
        .await?;
        match reply.status {
            304 => return Ok(Listing::Unchanged),
            // A completely empty repository has no tree yet.
            409 => {
                return Ok(Listing::Files {
                    etag: None,
                    files: Vec::new(),
                })
            }
            _ => {}
        }
        let reply = ok(reply)?;
        let tree: TreeResponse = reply.json()?;
        if tree.truncated {
            return Err(RemoteError::Other(
                t(
                    "repot innehåller för många filer",
                    "the repository contains too many files",
                )
                .to_string(),
            ));
        }
        let files = tree
            .tree
            .into_iter()
            .filter(|entry| entry.kind == "blob")
            .map(|entry| RemoteFile {
                path: entry.path,
                size: entry.size.unwrap_or(0),
                sha: entry.sha,
            })
            .collect();
        Ok(Listing::Files {
            etag: reply.etag,
            files,
        })
    }

    /// One file of the repository.
    pub async fn download(&self, path: &str) -> Result<Vec<u8>, RemoteError> {
        if !safe_path(path) {
            return Err(RemoteError::Other(
                t("ogiltig sökväg", "invalid path").to_string(),
            ));
        }
        let url = format!(
            "{}/repos/{}/contents/{}?ref={}",
            self.base,
            self.repo,
            path,
            encode(&self.branch)
        );
        let reply = ok(self.get(&url, "application/vnd.github.raw+json").await?)?;
        let mut body = reply.body;
        body.truncate(MAX_FILE_BYTES as usize + 1);
        Ok(body)
    }

    /// Many small text files in one request, through GitHub's GraphQL API.
    /// Files it does not return are left out; the caller fetches those one by one.
    pub async fn download_many(
        &self,
        paths: &[String],
    ) -> Result<Vec<(String, Vec<u8>)>, RemoteError> {
        let (owner, name) = self.repo.split_once('/').unwrap_or_default();
        let plain = |s: &str| {
            !s.is_empty()
                && s.bytes()
                    .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b'.' | b'/'))
        };
        if !plain(owner) || !plain(name) || !plain(&self.branch) {
            return Ok(Vec::new());
        }
        let mut fields = String::new();
        let mut asked = Vec::new();
        for (i, path) in paths.iter().enumerate() {
            if !safe_path(path) {
                continue;
            }
            fields.push_str(&format!(
                "f{i}: object(expression: \"{}:{path}\") {{ ... on Blob {{ text byteSize isBinary }} }} ",
                self.branch
            ));
            asked.push((i, path.clone()));
        }
        if asked.is_empty() {
            return Ok(Vec::new());
        }
        let query =
            format!("query {{ repository(owner: \"{owner}\", name: \"{name}\") {{ {fields} }} }}");
        let body = serde_json::json!({ "query": query }).to_string();
        let url = format!("{}/graphql", self.base);
        let reply = ok(fetch(
            "POST",
            &url,
            Some(&self.token),
            "application/json",
            None,
            Body::Json(body),
        )
        .await?)?;
        let parsed: GraphqlReply = reply.json()?;
        let Some(repository) = parsed.data.and_then(|d| d.repository) else {
            return Ok(Vec::new());
        };
        let mut out = Vec::new();
        for (i, path) in asked {
            let Some(blob) = repository.get(&format!("f{i}")) else {
                continue;
            };
            let binary = blob
                .get("isBinary")
                .and_then(|v| v.as_bool())
                .unwrap_or(true);
            let size = blob
                .get("byteSize")
                .and_then(|v| v.as_u64())
                .unwrap_or(u64::MAX);
            match blob.get("text").and_then(|v| v.as_str()) {
                Some(text) if !binary && size <= MAX_FILE_BYTES && text.len() as u64 == size => {
                    out.push((path, text.as_bytes().to_vec()));
                }
                _ => {}
            }
        }
        Ok(out)
    }

    /// Creates a NEW file. `Exists` if it is already there.
    pub async fn upload(&self, path: &str, bytes: &[u8]) -> Result<(), RemoteError> {
        if !safe_path(path) {
            return Err(RemoteError::Other(
                t("ogiltig sökväg", "invalid path").to_string(),
            ));
        }
        let url = format!("{}/repos/{}/contents/{}", self.base, self.repo, path);
        let name = path.rsplit('/').next().unwrap_or(path);
        let body = serde_json::json!({
            "message": format!("simq: {name}"),
            "content": base64_encode(bytes),
            "branch": self.branch,
        });
        ok(fetch(
            "PUT",
            &url,
            Some(&self.token),
            "application/vnd.github+json",
            None,
            Body::Json(body.to_string()),
        )
        .await?)
        .map(|_| ())
    }

    // ----- Uploaded files: release assets, as in the desktop app ----------
    //
    // Only removing works from a web page: GitHub sends no CORS headers for
    // uploads (uploads.github.com) or for the downloads it redirects to, so a
    // browser blocks both. The web app therefore offers links only.

    async fn file_release(
        &self,
        tag: &str,
        create: bool,
    ) -> Result<Option<ReleaseInfo>, RemoteError> {
        let accept = "application/vnd.github+json";
        let by_tag = format!("{}/repos/{}/releases/tags/{tag}", self.base, self.repo);
        let reply = self.get(&by_tag, accept).await?;
        match reply.status {
            200..=299 => return reply.json().map(Some),
            404 if create => {}
            404 => return Ok(None),
            _ => return Err(classify(&reply)),
        }
        let body = serde_json::json!({
            "tag_name": tag,
            "target_commitish": self.branch,
            "name": format!("SimQ files {}", tag.rsplit('-').next().unwrap_or_default()),
            "body": "Files uploaded through SimQ. Managed by the app, do not edit by hand.",
            "prerelease": true,
        });
        let url = format!("{}/repos/{}/releases", self.base, self.repo);
        let reply = fetch(
            "POST",
            &url,
            Some(&self.token),
            accept,
            None,
            Body::Json(body.to_string()),
        )
        .await?;
        match reply.status {
            200..=299 => reply.json().map(Some),
            // Someone else created it at the same moment.
            422 => ok(self.get(&by_tag, accept).await?)?.json().map(Some),
            _ => Err(classify(&reply)),
        }
    }

    async fn find_asset(
        &self,
        release_id: u64,
        name: &str,
    ) -> Result<Option<AssetInfo>, RemoteError> {
        for page in 1..=20 {
            let url = format!(
                "{}/repos/{}/releases/{release_id}/assets?per_page=100&page={page}",
                self.base, self.repo
            );
            let assets: Vec<AssetInfo> =
                ok(self.get(&url, "application/vnd.github+json").await?)?.json()?;
            if assets.is_empty() {
                break;
            }
            if let Some(asset) = assets.into_iter().find(|asset| asset.name == name) {
                return Ok(Some(asset));
            }
        }
        Ok(None)
    }

    /// Removes a user file. True if there was one to remove.
    pub async fn delete_file(&self, sha256: &str) -> Result<bool, RemoteError> {
        if !blobs::valid_sha256(sha256) {
            return Err(RemoteError::Other(
                t("ogiltig sökväg", "invalid path").to_string(),
            ));
        }
        let Some(release) = self.file_release(&file_bucket(sha256), false).await? else {
            return Ok(false);
        };
        let Some(asset) = self.find_asset(release.id, sha256).await? else {
            return Ok(false);
        };
        let url = format!(
            "{}/repos/{}/releases/assets/{}",
            self.base, self.repo, asset.id
        );
        let reply = fetch(
            "DELETE",
            &url,
            Some(&self.token),
            "application/vnd.github+json",
            None,
            Body::None,
        )
        .await?;
        match reply.status {
            200..=299 => Ok(true),
            404 => Ok(false),
            _ => {
                let _ = reply.text();
                Err(classify(&reply))
            }
        }
    }
}
