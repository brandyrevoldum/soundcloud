//! Decides which URLs stay inside the app and which open in the default browser.
//!
//! On macOS `on_navigation` also fires for iframes (captcha, sign-in widgets,
//! embeds), so it can't simply block every non-SoundCloud host. Instead:
//! - `on_navigation` catches SoundCloud's outbound redirector (gate.sc) and
//!   non-web schemes such as `mailto:`;
//! - `on_new_window` catches `target="_blank"` / `window.open` links;
//! - the injected page script turns plain clicks on outside links into
//!   `window.open`, so they also end up in `on_new_window`.

use tauri::{AppHandle, Url};
use tauri_plugin_opener::OpenerExt;

pub fn is_soundcloud_host(host: &str) -> bool {
    host == "soundcloud.com" || host.ends_with(".soundcloud.com")
}

/// Pop-ups that must stay in the app: SoundCloud itself and the sign-in
/// providers it uses (they talk back to the page through `window.opener`).
fn is_internal_popup(url: &Url) -> bool {
    if url.scheme() == "about" {
        return true;
    }
    let Some(host) = url.host_str() else {
        return false;
    };
    let path = url.path();
    is_soundcloud_host(host)
        || host == "accounts.google.com"
        || host == "appleid.apple.com"
        || ((host == "www.facebook.com" || host == "facebook.com" || host == "m.facebook.com")
            && (path.contains("/dialog/") || path.starts_with("/login")))
}

/// SoundCloud wraps outside links as `https://gate.sc/?url=<target>`.
fn unwrap_gate(url: &Url) -> Option<Url> {
    if !matches!(url.host_str(), Some("gate.sc") | Some("www.gate.sc")) {
        return None;
    }
    url.query_pairs()
        .find(|(key, _)| key == "url")
        .and_then(|(_, target)| Url::parse(&target).ok())
        .filter(|target| matches!(target.scheme(), "http" | "https"))
        .or_else(|| Some(url.clone()))
}

pub fn open_external(app: &AppHandle, url: &Url) {
    if let Err(error) = app.opener().open_url(url.as_str(), None::<&str>) {
        log::warn!("could not open {url} in the browser: {error}");
    }
}

/// `on_navigation` policy. Returns `true` to let the webview navigate.
pub fn allow_navigation(app: &AppHandle, url: &Url) -> bool {
    match url.scheme() {
        "http" | "https" => {
            if let Some(target) = unwrap_gate(url) {
                open_external(app, &target);
                return false;
            }
            true
        }
        // In-page schemes the webview handles itself.
        "about" | "data" | "blob" | "javascript" => true,
        // mailto:, itms-apps:, spotify: and friends.
        _ => {
            open_external(app, url);
            false
        }
    }
}

/// `on_new_window` policy. Returns `true` to allow the pop-up in the app.
pub fn allow_new_window(app: &AppHandle, url: &Url) -> bool {
    if is_internal_popup(url) {
        return true;
    }
    let target = unwrap_gate(url).unwrap_or_else(|| url.clone());
    open_external(app, &target);
    false
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn gate_links_are_unwrapped() {
        let url = Url::parse("https://gate.sc/?url=https%3A%2F%2Finstagram.com%2Fsomeone&token=x").unwrap();
        assert_eq!(unwrap_gate(&url).unwrap().as_str(), "https://instagram.com/someone");
    }

    #[test]
    fn popups() {
        let p = |s: &str| is_internal_popup(&Url::parse(s).unwrap());
        assert!(p("https://secure.soundcloud.com/connect"));
        assert!(p("https://accounts.google.com/o/oauth2/auth"));
        assert!(p("https://www.facebook.com/v12.0/dialog/oauth?x=1"));
        assert!(!p("https://www.facebook.com/someartist"));
        assert!(!p("https://open.spotify.com/artist/1"));
        assert!(!p("https://notsoundcloud.com/"));
    }
}
