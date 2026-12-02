//! Where the door lives: a GitHub repository in the app, memory in the tests.

use serde::Deserialize;

use crate::github::{base64_encode, safe_path, RemoteError};
use crate::i18n::t;

/// The few file operations the door needs.
#[allow(async_fn_in_trait)] // only used inside the crate, with known types
pub trait DoorStore {
    /// A file's content, or `None` if there is no such file.
    async fn get(&self, path: &str) -> Result<Option<Vec<u8>>, RemoteError>;
    /// Creates or replaces a file.
    async fn put(&self, path: &str, bytes: &[u8], message: &str) -> Result<(), RemoteError>;
    /// True if there was a file to remove.
    async fn delete(&self, path: &str) -> Result<bool, RemoteError>;
    /// The paths of the `.json` files directly in `dir`.
    async fn list(&self, dir: &str) -> Result<Vec<String>, RemoteError>;
}

/// GitHub's API. A test build can point it elsewhere with `SIMQ_API_BASE` at
/// build time, never at run time, so that a link cannot send a key elsewhere.
pub fn api_base() -> &'static str {
    option_env!("SIMQ_API_BASE").unwrap_or("https://api.github.com")
}

/// Largest file the door reads.
const MAX_DOOR_FILE: usize = 64 * 1024;

/// A door repository on GitHub. Without a token it can only read, which is
/// all that logging in needs (the door repository is public).
pub struct GithubDoor {
    pub repo: String,
    pub token: Option<String>,
}

#[derive(Deserialize)]
struct Entry {
    path: String,
    #[serde(rename = "type")]
    kind: String,
    #[serde(default)]
    sha: String,
}

/// One HTTP request: (status, body). Only a network failure is an error.
async fn send(
    method: &str,
    url: &str,
    token: Option<&str>,
    accept: &str,
    body: Option<String>,
) -> Result<(u16, Vec<u8>), RemoteError> {
    #[cfg(not(target_arch = "wasm32"))]
    {
        use std::io::Read;
        let agent = ureq::AgentBuilder::new()
            .timeout_connect(std::time::Duration::from_secs(8))
            .timeout(std::time::Duration::from_secs(25))
            .build();
        let mut request = agent
            .request(method, url)
            .set("Accept", accept)
            .set("X-GitHub-Api-Version", "2022-11-28")
            .set("User-Agent", "simq");
        if let Some(token) = token {
            request = request.set("Authorization", &format!("Bearer {token}"));
        }
        let result = match body {
            Some(body) => request
                .set("Content-Type", "application/json")
                .send_string(&body),
            None => request.call(),
        };
        let response = match result {
            Ok(response) => response,
            Err(ureq::Error::Status(_, response)) => response,
            Err(ureq::Error::Transport(e)) => return Err(RemoteError::Offline(e.to_string())),
        };
        let status = response.status();
        let mut bytes = Vec::new();
        response
            .into_reader()
            .take(MAX_DOOR_FILE as u64 * 2 + 1)
            .read_to_end(&mut bytes)
            .map_err(|e| RemoteError::Offline(e.to_string()))?;
        Ok((status, bytes))
    }
    #[cfg(target_arch = "wasm32")]
    {
        crate::web::github::send(method, url, token, accept, body).await
    }
}

fn status_error(status: u16) -> RemoteError {
    match status {
        401 | 403 => RemoteError::Denied,
        404 => RemoteError::NotFound,
        409 => RemoteError::Conflict,
        422 => RemoteError::Exists,
        code => RemoteError::Other(format!("HTTP {code}")),
    }
}

impl GithubDoor {
    fn url(&self, path: &str) -> Result<String, RemoteError> {
        if !safe_path(path) {
            return Err(RemoteError::Other(
                t("ogiltig sökväg", "invalid path").to_string(),
            ));
        }
        Ok(format!(
            "{}/repos/{}/contents/{path}",
            api_base(),
            self.repo
        ))
    }

    /// The file's current version id, needed to replace or remove it.
    async fn sha(&self, path: &str) -> Result<Option<String>, RemoteError> {
        let (status, body) = send(
            "GET",
            &self.url(path)?,
            self.token.as_deref(),
            "application/vnd.github+json",
            None,
        )
        .await?;
        match status {
            200 => Ok(serde_json::from_slice::<Entry>(&body).ok().map(|e| e.sha)),
            404 => Ok(None),
            code => Err(status_error(code)),
        }
    }
}

impl DoorStore for GithubDoor {
    async fn get(&self, path: &str) -> Result<Option<Vec<u8>>, RemoteError> {
        let (status, body) = send(
            "GET",
            &self.url(path)?,
            self.token.as_deref(),
            "application/vnd.github.raw+json",
            None,
        )
        .await?;
        match status {
            200 if body.len() <= MAX_DOOR_FILE => Ok(Some(body)),
            200 => Err(RemoteError::Other(
                t("filen är för stor", "the file is too large").to_string(),
            )),
            404 => Ok(None),
            code => Err(status_error(code)),
        }
    }

    async fn put(&self, path: &str, bytes: &[u8], message: &str) -> Result<(), RemoteError> {
        let mut body = serde_json::json!({ "message": message, "content": base64_encode(bytes) });
        if let Some(sha) = self.sha(path).await? {
            body["sha"] = serde_json::json!(sha);
        }
        let (status, _) = send(
            "PUT",
            &self.url(path)?,
            self.token.as_deref(),
            "application/vnd.github+json",
            Some(body.to_string()),
        )
        .await?;
        if (200..300).contains(&status) {
            Ok(())
        } else {
            Err(status_error(status))
        }
    }

    async fn delete(&self, path: &str) -> Result<bool, RemoteError> {
        let Some(sha) = self.sha(path).await? else {
            return Ok(false);
        };
        let body = serde_json::json!({ "message": "simq: remove member", "sha": sha });
        let (status, _) = send(
            "DELETE",
            &self.url(path)?,
            self.token.as_deref(),
            "application/vnd.github+json",
            Some(body.to_string()),
        )
        .await?;
        match status {
            200..=299 => Ok(true),
            404 => Ok(false),
            code => Err(status_error(code)),
        }
    }

    async fn list(&self, dir: &str) -> Result<Vec<String>, RemoteError> {
        let (status, body) = send(
            "GET",
            &self.url(dir)?,
            self.token.as_deref(),
            "application/vnd.github+json",
            None,
        )
        .await?;
        match status {
            200 => {
                let entries: Vec<Entry> =
                    serde_json::from_slice(&body).map_err(|e| RemoteError::Other(e.to_string()))?;
                Ok(entries
                    .into_iter()
                    .filter(|e| e.kind == "file" && e.path.ends_with(".json") && safe_path(&e.path))
                    .map(|e| e.path)
                    .collect())
            }
            404 => Ok(Vec::new()),
            code => Err(status_error(code)),
        }
    }
}

/// A door in memory, for the tests.
#[cfg(test)]
#[derive(Default)]
pub struct MemoryDoor(pub std::cell::RefCell<std::collections::BTreeMap<String, Vec<u8>>>);

#[cfg(test)]
impl DoorStore for MemoryDoor {
    async fn get(&self, path: &str) -> Result<Option<Vec<u8>>, RemoteError> {
        Ok(self.0.borrow().get(path).cloned())
    }
    async fn put(&self, path: &str, bytes: &[u8], _message: &str) -> Result<(), RemoteError> {
        self.0.borrow_mut().insert(path.to_string(), bytes.to_vec());
        Ok(())
    }
    async fn delete(&self, path: &str) -> Result<bool, RemoteError> {
        Ok(self.0.borrow_mut().remove(path).is_some())
    }
    async fn list(&self, dir: &str) -> Result<Vec<String>, RemoteError> {
        let prefix = format!("{dir}/");
        Ok(self
            .0
            .borrow()
            .keys()
            .filter(|k| k.starts_with(&prefix) && !k[prefix.len()..].contains('/'))
            .cloned()
            .collect())
    }
}
