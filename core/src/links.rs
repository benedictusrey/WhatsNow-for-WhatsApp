//! Which links belong to WhatsNow, and how they reach a chat.

use url::Url;

pub fn external_web_url(url: &Url) -> bool {
    matches!(url.scheme(), "http" | "https") && !whatsapp_family_host(url)
}

/// Exact host names; see `whatsapp_family_host`.
pub const WHATSAPP_HOSTS: [&str; 9] = [
    "web.whatsapp.com",
    "wa.me",
    "chat.whatsapp.com",
    "call.whatsapp.com",
    "www.whatsapp.com",
    "whatsapp.com",
    "api.whatsapp.com",
    "event.whatsapp.com",
    "v.whatsapp.com",
];

/// The WhatsApp host family that always stays inside WhatsNow. EXACT host
/// equality only (no subdomain suffixes): `web.whatsapp.com.evil.com` or
/// `faq.whatsapp.com` (not on the user's list) keep the external-browser
/// flow. The chat host `web.whatsapp.com` is included so the existing
/// chat/in-page flow is unchanged; the rest are the hosts the user listed
/// as "verified links should open in WhatsNow, not the browser".
pub fn whatsapp_family_host(url: &Url) -> bool {
    url.host_str().is_some_and(|host| {
        WHATSAPP_HOSTS
            .iter()
            .any(|known| host.eq_ignore_ascii_case(known))
    })
}

/// Whether a `window.open` request from the WhatsApp page should become a real
/// popup window instead of being denied. Pure and unit-tested: ONLY
/// WhatsApp-family pages may spawn a window — every other host keeps the
/// external-browser flow.
pub fn whatsapp_popup_allowed(url: &Url) -> bool {
    url.scheme() == "https" && whatsapp_family_host(url)
}

/// Whether a popup URL is a Web Calling call stage (call.whatsapp.com/...) or
/// the account window navigating to a call URL in place. Call stages keep
/// their dedicated always-on-top window (the 2.6.0 fix); every other family
/// URL shares the reusable content popup. Pure and unit-tested.
pub fn is_whatsapp_call_url(url: &Url) -> bool {
    if url.scheme() != "https" {
        return false;
    }
    url.host_str().is_some_and(|host| {
        host.eq_ignore_ascii_case("call.whatsapp.com")
            || (host.eq_ignore_ascii_case("web.whatsapp.com")
                && (url.path() == "/call" || url.path().starts_with("/call/")))
    })
}

/// The script that drives a deep link through the bridge's open-by-phone
/// flow (row match → trusted click; unlisted number → native New chat search).
fn deep_link_open_by_phone_script(phone: &str, text: Option<&str>) -> String {
    let phone_json = serde_json::to_string(phone).unwrap_or_else(|_| "\"\"".into());
    let text_json = serde_json::to_string(&text).unwrap_or_else(|_| "null".into());
    format!(
        "Promise.resolve(window.__whatsnowOpenChatByPhone ? \
         window.__whatsnowOpenChatByPhone({phone_json}, {text_json}) : 'no-bridge')\
         .catch(function(){{return 'no-bridge';}});"
    )
}

/// The page script that opens the chat a WhatsApp link points to, or `None` when
/// the link names no phone number. WhatsApp Web keeps chats out of its URLs, so
/// navigating the page cannot do this.
pub fn open_chat_script(url: &str) -> Option<String> {
    let url = Url::parse(url).ok().filter(whatsapp_family_host)?;
    let find = |names: &[&str]| {
        url.query_pairs()
            .find(|(key, _)| names.iter().any(|name| key.eq_ignore_ascii_case(name)))
            .map(|(_, value)| value.into_owned())
    };
    let phone = find(&["phone"]).filter(|phone| !phone.is_empty())?;
    let text = find(&["text", "body"]);
    Some(deep_link_open_by_phone_script(&phone, text.as_deref()))
}

/// A web link that may be handed to the browser.
pub fn openable_url(value: &str) -> Result<Url, String> {
    let url = Url::parse(value).map_err(|_| "invalid link".to_string())?;
    if !matches!(url.scheme(), "http" | "https") || url.host_str().is_none() {
        return Err("only http and https links can be opened".into());
    }
    if value.len() > 8_192 {
        return Err("link is too long".into());
    }
    Ok(url)
}

/// The URI scheme WhatsNow claims on Windows.
pub const SCHEME: &str = "whatsapp";

/// Detect a `whatsapp://` deep link among command-line arguments.
///
/// Windows passes the URI as one argument (quoted, so it stays a single
/// `argv` entry). Returns the raw URI. Pure and unit-tested.
pub fn deep_link_in_args(args: &[String]) -> Option<String> {
    let prefix = format!("{SCHEME}://");
    args.iter()
        .find(|arg| arg.to_ascii_lowercase().starts_with(&prefix))
        .cloned()
}

/// Convert a `whatsapp://` deep link into the equivalent
/// `https://web.whatsapp.com/...` URL the chat webview can navigate to.
///
/// Only the documented deep-link host (`send`) is accepted, and only
/// `phone` / `text` / `type` / `body` parameters survive: everything else
/// (including an unexpected host) is dropped, so a crafted link can never
/// smuggle extra query parameters or an arbitrary page past the webview's
/// navigation policy. Returns `None` for anything that cannot be converted.
///
/// The trailing slash matters: Windows normalizes every URI it launches —
/// `whatsapp://send?phone=…` reaches the handler as
/// `whatsapp://send/?phone=…` (capture-verified against the real browser→
/// ShellExecute flow) — so a `send/` host (the RFC 3986 authority path for
/// opaque hierarchical schemes) must be accepted as `send`, not refused.
/// Pure and unit-tested with the OS-normalized shape.
pub fn deep_link_url(raw: &str) -> Option<String> {
    let prefix = raw.get(..11)?;
    if !prefix.eq_ignore_ascii_case("whatsapp://") {
        return None;
    }
    let rest = &raw[11..];
    if rest.is_empty() {
        return None;
    }
    let (host, query) = match rest.split_once('?') {
        Some((host, query)) => (host, Some(query)),
        None => (rest, None),
    };
    // Length bound: refuse absurd links before doing any work.
    if raw.len() > 2_048 {
        return None;
    }
    // Windows/Chromium hand the handler `send/` (trailing slash); the spec
    // shape is `send`. Trim the slash, but only one: `send//` stays refused.
    let host = host.strip_suffix('/').unwrap_or(host);
    if !host.eq_ignore_ascii_case("send") {
        return None;
    }
    let mut out = String::from("https://web.whatsapp.com/send");
    let mut first = true;
    if let Some(query) = query {
        for pair in query.split('&') {
            if pair.is_empty() {
                continue;
            }
            let key = pair.split('=').next().unwrap_or("");
            if !matches!(
                key.to_ascii_lowercase().as_str(),
                "phone" | "text" | "type" | "body"
            ) {
                continue;
            }
            out.push(if first { '?' } else { '&' });
            first = false;
            out.push_str(pair);
        }
    }
    Some(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_web_links_outside_whatsapp_are_external() {
        let whatsapp = Url::parse("https://web.whatsapp.com/send/").unwrap();
        let external = Url::parse("https://example.com/article").unwrap();
        let file = Url::parse("file:///C:/private.txt").unwrap();
        assert!(!external_web_url(&whatsapp));
        assert!(external_web_url(&external));
        assert!(!external_web_url(&file));
    }

    #[test]
    fn deep_link_delivery_targets_the_bridge_open_by_phone() {
        // The drain path hands the phone to the bridge's
        // __whatsnowOpenChatByPhone (row match → trusted click; unknown →
        // deliberately nothing). The eval script must call it with the JSON
        // phone.
        let script = deep_link_open_by_phone_script("6281234567890", Some("Hello & welcome"));
        assert!(script.contains("__whatsnowOpenChatByPhone"));
        assert!(script.contains("\"6281234567890\""));
        assert!(script.contains("\"Hello & welcome\""));
        // Absent bridge degrades to a logged no-op string, not a throw.
        assert!(script.contains("'no-bridge'"));
        // The promise chain swallows rejections (no unhandled rejection).
        assert!(script.contains(".catch("));
    }

    #[test]
    fn every_user_listed_whatsapp_host_stays_inside_whatsnow() {
        // The user's list of hosts that must "open WhatsNow, not the browser":
        // every one of them is in the family, on either scheme, in any case.
        for host in [
            "api.whatsapp.com",
            "www.whatsapp.com",
            "event.whatsapp.com",
            "call.whatsapp.com",
            "wa.me",
            "v.whatsapp.com",
            "whatsapp.com",
            "chat.whatsapp.com",
            "web.whatsapp.com",
        ] {
            let https = Url::parse(&format!("https://{host}/x")).unwrap();
            let http = Url::parse(&format!("http://{host}/x")).unwrap();
            assert!(whatsapp_family_host(&https), "{host} must be in the family");
            assert!(whatsapp_family_host(&http), "{host} must be in the family");
            assert!(
                !external_web_url(&https),
                "{host} must not go to the browser"
            );
            let upper = Url::parse(&format!("https://{}/x", host.to_uppercase())).unwrap();
            assert!(
                whatsapp_family_host(&upper),
                "{host} match is case-insensitive"
            );
        }
    }

    #[test]
    fn family_matching_is_exact_and_never_swallows_lookalikes() {
        // Subdomain suffixing is the classic spoof: none of these may match.
        for hostile in [
            "https://web.whatsapp.com.evil.example.com/call",
            "https://wa.me.evil.example.com/x",
            "https://whatsapp.com.example.com/x",
            "https://evilsite.com/?url=wa.me",
            "https://wa.me.evil/x",
        ] {
            let url = Url::parse(hostile).unwrap();
            assert!(!whatsapp_family_host(&url), "{hostile} must NOT be family");
            assert!(external_web_url(&url), "{hostile} must go to the browser");
        }
        // A path that merely MENTIONS a family host is not the host itself.
        let deep = Url::parse("https://example.com/redirect?url=https://wa.me/123").unwrap();
        assert!(external_web_url(&deep));
        // Subdomains NOT on the user's list keep today's browser flow.
        let faq = Url::parse("https://faq.whatsapp.com/x").unwrap();
        assert!(external_web_url(&faq));
    }

    #[test]
    fn call_links_now_open_inside_whatsnow() {
        // The 2.6.0 regression fix narrowed to web.whatsapp.com only; the
        // link-routing extension must let call/invite links spawn/reuse a
        // window instead of falling to the external browser.
        for link in [
            "https://call.whatsapp.com/abc123",
            "https://chat.whatsapp.com/inviteCode",
            "https://wa.me/15551234567",
        ] {
            let url = Url::parse(link).unwrap();
            assert!(whatsapp_popup_allowed(&url), "{link} may open a window");
            assert!(!external_web_url(&url), "{link} stays inside WhatsNow");
        }
        // Plain-http and non-WhatsApp hosts still never spawn windows.
        assert!(!whatsapp_popup_allowed(
            &Url::parse("http://wa.me/1").unwrap()
        ));
        assert!(!whatsapp_popup_allowed(
            &Url::parse("https://example.com/x").unwrap()
        ));
    }

    #[test]
    fn call_urls_keep_their_dedicated_window() {
        assert!(is_whatsapp_call_url(
            &Url::parse("https://web.whatsapp.com/call/ABC123").unwrap()
        ));
        assert!(is_whatsapp_call_url(
            &Url::parse("https://web.whatsapp.com/call").unwrap()
        ));
        assert!(!is_whatsapp_call_url(
            &Url::parse("https://web.whatsapp.com/callback").unwrap()
        ));
        assert!(!is_whatsapp_call_url(
            &Url::parse("http://call.whatsapp.com/abc").unwrap()
        ));
        // Call stages are the one family URL with special window behavior
        // (always-on-top, dedicated per-call window — the 2.6.0 fix).
        assert!(is_whatsapp_call_url(
            &Url::parse("https://call.whatsapp.com/abc123").unwrap()
        ));
        assert!(is_whatsapp_call_url(
            &Url::parse("https://CALL.WHATSAPP.COM/abc").unwrap()
        ));
        // Every other family host is content, not a call stage.
        for link in [
            "https://chat.whatsapp.com/invite",
            "https://wa.me/15551234567",
            "https://www.whatsapp.com/privacy",
            "https://web.whatsapp.com/send?phone=1",
        ] {
            assert!(!is_whatsapp_call_url(&Url::parse(link).unwrap()), "{link}");
        }
    }

    #[test]
    fn only_whatsapp_pages_may_spawn_a_call_popup() {
        // The Web Calling call stage arrives as window.open on the SAME origin.
        // Anything else must keep the old behavior (external browser / deny) —
        // a broad allow would let any page spawn app windows.
        let allowed = |s: &str| whatsapp_popup_allowed(&Url::parse(s).unwrap());
        assert!(allowed("https://web.whatsapp.com/call/ABC123"));
        assert!(
            allowed("https://WEB.WHATSAPP.com/"),
            "host match is case-insensitive"
        );
        assert!(
            !allowed("http://web.whatsapp.com/"),
            "plain http never spawns a window"
        );
        assert!(!allowed("https://evil.example.com/call"));
        assert!(!allowed("https://web.whatsapp.com.evil.example.com/"));
        assert!(!allowed("file:///C:/private.txt"));
    }

    #[test]
    fn deep_link_is_found_among_command_line_arguments() {
        assert_eq!(
            deep_link_in_args(&[
                "C:\\Program Files\\WhatsNow\\WhatsNow.exe".to_string(),
                "whatsapp://send?phone=15551234567".to_string(),
            ]),
            Some("whatsapp://send?phone=15551234567".to_string())
        );
        // A bare executable invocation (autostart) finds nothing.
        assert_eq!(deep_link_in_args(&["WhatsNow.exe".to_string()]), None);
        // An https link is NOT a deep link (default-browser flow, never ours).
        assert_eq!(
            deep_link_in_args(&["https://wa.me/15551234567".to_string()]),
            None
        );
        assert_eq!(deep_link_in_args(&[]), None);
    }

    #[test]
    fn send_links_convert_to_web_whatsapp_com() {
        assert_eq!(
            deep_link_url("wHaTsApP://send/?phone=15551234567").as_deref(),
            Some("https://web.whatsapp.com/send?phone=15551234567")
        );
        assert_eq!(
            deep_link_url("whatsapp://send?phone=15551234567").as_deref(),
            Some("https://web.whatsapp.com/send?phone=15551234567")
        );
        assert_eq!(
            deep_link_url("whatsapp://send?phone=15551234567&text=Hello%20there").as_deref(),
            Some("https://web.whatsapp.com/send?phone=15551234567&text=Hello%20there")
        );
        // Case-insensitive scheme; phone/text/type/body survive, junk drops.
        assert_eq!(
            deep_link_url("WHATSAPP://send?PHONE=1&text=hi&junk=x").as_deref(),
            Some("https://web.whatsapp.com/send?PHONE=1&text=hi")
        );
        // A bare send link (no query) still lands on the composer.
        assert_eq!(
            deep_link_url("whatsapp://send").as_deref(),
            Some("https://web.whatsapp.com/send")
        );
        // THE REAL-WORLD SHAPE: Windows normalizes every URI it launches, so
        // browsers hand the handler `whatsapp://send/?phone=…` (trailing
        // slash after the host). Captured live from the actual ShellExecute
        // flow — this exact shape used to be refused, silently dropping
        // every browser-originated wa.me click (app raised, nothing else).
        assert_eq!(
            deep_link_url("whatsapp://send/?phone=6281234567890").as_deref(),
            Some("https://web.whatsapp.com/send?phone=6281234567890")
        );
        assert_eq!(
            deep_link_url(
                "whatsapp://send/?phone=6281234567890&text=Hi&type=phone_number&app_absent=0"
            )
            .as_deref(),
            // app_absent (wa.me's redirect decoration) is deliberately NOT on
            // the allow-list — the composer needs only phone/text/type/body.
            Some("https://web.whatsapp.com/send?phone=6281234567890&text=Hi&type=phone_number")
        );
        // Scheme case-insensitivity combines with the trailing slash.
        assert_eq!(
            deep_link_url("WHATSAPP://SEND/?phone=15551234567").as_deref(),
            Some("https://web.whatsapp.com/send?phone=15551234567")
        );
    }

    #[test]
    fn foreign_or_malformed_deep_links_are_rejected() {
        assert!(deep_link_url("").is_none());
        assert!(deep_link_url("whatsapp://").is_none());
        // Only the documented `send` host converts; unknown hosts are refused
        // so a crafted URI can never navigate the chat webview off-policy.
        assert!(deep_link_url("whatsapp://chat?id=123").is_none());
        assert!(deep_link_url("whatsapp://evil.example.com/send").is_none());
        assert!(deep_link_url("https://wa.me/15551234567").is_none());
        // The slash is trimmed once: a doubled slash stays refused, and a
        // path under `send/` is not the send host either.
        assert!(deep_link_url("whatsapp://send//?phone=15551234567").is_none());
        assert!(deep_link_url("whatsapp://send/extra?phone=15551234567").is_none());
        // Absurd length is refused before any parsing work.
        let long = format!("whatsapp://send?phone={}", "1".repeat(4_096));
        assert!(deep_link_url(&long).is_none());
    }

    #[test]
    fn scheme_constant_is_the_documented_one() {
        assert_eq!(SCHEME, "whatsapp");
    }

    #[test]
    fn a_link_without_a_phone_number_opens_no_chat() {
        let script = open_chat_script("https://web.whatsapp.com/send?PHONE=1555&body=Hi%20you");
        let script = script.unwrap();
        assert!(script.contains("\"1555\"") && script.contains("\"Hi you\""));
        for link in [
            "https://web.whatsapp.com/send",
            "https://web.whatsapp.com/send?phone=",
            "https://example.com/send?phone=1555",
            "nonsense",
        ] {
            assert!(open_chat_script(link).is_none(), "{link}");
        }
    }
}
