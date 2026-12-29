//! Opens trusted web and email links with the user's default apps.

use crate::system::open_link::open_link;

/// Opens an HTTP(S) URL with the platform's default browser, or a `mailto:`
/// link with the default mail app. Every other scheme — `file:`, custom
/// protocol handlers — is refused, so a link can only ever reach a browser or
/// a compose window.
#[tauri::command]
pub async fn open_external_url(url: String) -> Result<(), String> {
    let parsed = url::Url::parse(&url).map_err(|error| format!("invalid URL: {error}"))?;
    if !matches!(parsed.scheme(), "http" | "https" | "mailto") {
        return Err("only web and email links can be opened".to_owned());
    }

    // Waits for the hand-off, so a launch that failed is reported instead of
    // looking like a dead click.
    tokio::task::spawn_blocking(move || open_link(&url))
        .await
        .map_err(|error| format!("link launcher task failed: {error}"))?
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn rejects_non_web_urls() {
        let result = open_external_url("file:///etc/passwd".to_owned()).await;
        assert_eq!(
            result,
            Err("only web and email links can be opened".to_owned())
        );
    }

    #[tokio::test]
    async fn rejects_script_urls() {
        let result = open_external_url("javascript:alert(1)".to_owned()).await;
        assert_eq!(
            result,
            Err("only web and email links can be opened".to_owned())
        );
    }
}
