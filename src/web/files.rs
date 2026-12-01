//! Files in the browser: saving the exported list as a download, and
//! removing uploaded files that no request uses any more.

use std::path::PathBuf;

use wasm_bindgen::JsCast;

use crate::blobs::{self, FileRef};
use crate::fsx;
use crate::github::GithubConfig;
use crate::web::github::WebGithub;

/// Hands `bytes` to the browser as a download called `name`.
pub fn save(name: &str, bytes: &[u8], mime: &str) -> Result<(), String> {
    let fail = |e: wasm_bindgen::JsValue| format!("{e:?}");
    let array = js_sys::Array::new();
    array.push(&js_sys::Uint8Array::from(bytes).into());
    let options = web_sys::BlobPropertyBag::new();
    options.set_type(mime);
    let blob =
        web_sys::Blob::new_with_u8_array_sequence_and_options(&array, &options).map_err(fail)?;
    let url = web_sys::Url::create_object_url_with_blob(&blob).map_err(fail)?;
    let document = web_sys::window()
        .and_then(|w| w.document())
        .ok_or("no document")?;
    let link: web_sys::HtmlAnchorElement = document
        .create_element("a")
        .map_err(fail)?
        .dyn_into()
        .map_err(|_| "no link".to_string())?;
    link.set_href(&url);
    link.set_download(name);
    link.click();
    let _ = web_sys::Url::revoke_object_url(&url);
    Ok(())
}

/// Removes uploaded files that no request uses any more. Returns how many.
pub async fn remove(
    folder: Option<PathBuf>,
    github: Option<GithubConfig>,
    files: &[FileRef],
) -> Result<usize, String> {
    let remote = github.map(|config| WebGithub::new(&config));
    let mut removed = 0;
    for file in files {
        if !blobs::valid_sha256(&file.sha256) {
            continue;
        }
        let mut found = false;
        if let Some(folder) = &folder {
            found |= fsx::remove_file(folder.join(blobs::FILES_DIR).join(&file.sha256)).is_ok();
        }
        if let Some(remote) = &remote {
            found |= remote
                .delete_file(&file.sha256)
                .await
                .map_err(|e| e.text())?;
        }
        removed += usize::from(found);
    }
    Ok(removed)
}
