//! Reads one public web page. Addresses inside this machine or the home network are refused, also behind a redirect.
use crate::err::{ApiError, R, bad};
use futures::StreamExt;
use std::{
    net::{IpAddr, SocketAddr},
    time::Duration,
};

pub fn public(ip: IpAddr) -> bool {
    match ip {
        IpAddr::V4(v) => {
            let o = v.octets();
            !(v.is_private()
                || v.is_loopback()
                || v.is_link_local()
                || v.is_unspecified()
                || v.is_broadcast()
                || v.is_multicast()
                || v.is_documentation()
                || o[0] == 0
                || o[0] >= 240
                || (o[0] == 100 && (64..128).contains(&o[1]))
                || (o[0] == 192 && o[1] == 0 && o[2] == 0)
                || (o[0] == 198 && (18..20).contains(&o[1])))
        }
        IpAddr::V6(v) => {
            if let Some(m) = v.to_ipv4_mapped() {
                return public(m.into());
            }
            let s = v.segments();
            // Only global unicast, without the ranges that carry an IPv4 address inside.
            (s[0] & 0xe000) == 0x2000
                && s[0] != 0x2002
                && !(s[0] == 0x2001 && s[1] < 0x200)
                && !(s[0] == 0x2001 && s[1] == 0xdb8)
        }
    }
}
/// Looks up a host, and refuses one that is not on the public internet.
pub async fn find(url: &url::Url) -> R<(String, Vec<SocketAddr>)> {
    let host = url
        .host_str()
        .ok_or_else(|| bad("The address is not valid."))?
        .trim_matches(['[', ']'])
        .to_string();
    let port = url.port_or_known_default().unwrap_or(443);
    let found: Vec<SocketAddr> = tokio::net::lookup_host((host.as_str(), port))
        .await
        .map_err(|_| bad("The address could not be found."))?
        .collect();
    if found.is_empty() || found.iter().any(|a| !public(a.ip())) {
        return Err(bad("This address is not on the public internet."));
    }
    Ok((host, found))
}
/// Checks URL syntax and the user's blocked sites before any request is made.
pub(crate) fn check(url: &url::Url, blocked: &[String]) -> R<()> {
    if !matches!(url.scheme(), "http" | "https")
        || !url.username().is_empty()
        || url.password().is_some()
    {
        return Err(bad("Only plain http and https addresses can be read."));
    }
    let host = url
        .host_str()
        .ok_or_else(|| bad("The address is not valid."))?;
    if crate::prefs::is_blocked(host, blocked) {
        return Err(bad(format!("You blocked the website {host} in Settings.")));
    }
    Ok(())
}

/// Reads an address, unless it, or one it leads to, is on a website that the person blocked.
pub async fn get(address: &str, most: usize, blocked: &[String]) -> R<(Vec<u8>, String)> {
    let mut url = url::Url::parse(address.trim()).map_err(|_| bad("The address is not valid."))?;
    for _ in 0..5 {
        check(&url, blocked)?;
        let (host, found) = find(&url).await?;
        // The connection goes to the address that was checked, whatever the name says a moment later.
        let client = reqwest::Client::builder()
            .resolve_to_addrs(&host, &found)
            .redirect(reqwest::redirect::Policy::none())
            .no_proxy()
            .timeout(Duration::from_secs(20))
            .build()
            .map_err(crate::err::internal)?;
        let resp = client
            .get(url.clone())
            .header("user-agent", "EomaraAI")
            .send()
            .await
            .map_err(|_| ApiError::new(502, "The address did not answer."))?;
        if resp.status().is_redirection() {
            let to = resp
                .headers()
                .get("location")
                .and_then(|v| v.to_str().ok())
                .ok_or_else(|| bad("The address leads nowhere."))?;
            url = url
                .join(to)
                .map_err(|_| bad("The address leads nowhere."))?;
            continue;
        }
        if !resp.status().is_success() {
            return Err(ApiError::new(
                502,
                format!(
                    "The address answered with status {}.",
                    resp.status().as_u16()
                ),
            ));
        }
        let kind = resp
            .headers()
            .get("content-type")
            .and_then(|v| v.to_str().ok())
            .unwrap_or("")
            .to_string();
        let (mut out, mut body) = (vec![], resp.bytes_stream());
        while let Some(c) = body.next().await {
            out.extend(c.map_err(|_| ApiError::new(502, "The connection was lost."))?);
            if out.len() > most {
                return Err(bad("The page is too large."));
            }
        }
        return Ok((out, kind));
    }
    Err(bad("The address redirects too often."))
}
/// The readable text of a page.
pub fn html_text(html: &str) -> String {
    use regex::Regex;
    use std::sync::LazyLock;
    static HIDDEN: LazyLock<Regex> = LazyLock::new(|| {
        Regex::new(r"(?is)<script\b.*?</script>|<style\b.*?</style>|<noscript\b.*?</noscript>|<svg\b.*?</svg>|<!--.*?-->").unwrap()
    });
    static BREAK: LazyLock<Regex> = LazyLock::new(|| {
        Regex::new(r"(?i)<(?:br|/p|/div|/li|/h[1-6]|/tr|/section|/article)\b[^>]*>").unwrap()
    });
    static TAG: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?s)<[^>]*>").unwrap());
    let t = HIDDEN.replace_all(html, " ");
    let t = BREAK.replace_all(&t, "\n");
    let t = crate::docs::unescape(&TAG.replace_all(&t, " "));
    t.lines()
        .map(|l| l.split_whitespace().collect::<Vec<_>>().join(" "))
        .filter(|l| !l.is_empty())
        .collect::<Vec<_>>()
        .join("\n")
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn only_public_addresses() {
        for a in [
            "127.0.0.1",
            "10.0.0.1",
            "192.168.1.1",
            "169.254.169.254",
            "100.64.0.1",
            "0.0.0.0",
            "::1",
            "::ffff:127.0.0.1",
            "fe80::1",
            "fd00::1",
            "2002:7f00:1::",
        ] {
            assert!(!public(a.parse().unwrap()), "{a}");
        }
        for a in ["1.1.1.1", "2606:4700:4700::1111"] {
            assert!(public(a.parse().unwrap()), "{a}");
        }
    }
    #[tokio::test]
    async fn refuses_this_machine() {
        assert!(get("http://127.0.0.1:11434/", 100, &[]).await.is_err());
        assert!(get("file:///etc/passwd", 100, &[]).await.is_err());
        assert!(get("http://localhost/", 100, &[]).await.is_err());
    }
    #[tokio::test]
    async fn a_blocked_website_is_not_even_looked_up() {
        let e = get("https://www.shop.test/x", 100, &["shop.test".into()]).await;
        assert!(e.unwrap_err().msg.contains("You blocked"));
    }
    #[test]
    fn text_of_a_page() {
        assert_eq!(
            html_text("<h1>A &amp; B</h1><script>x</script><p>c  d</p>"),
            "A & B\nc d"
        );
    }
}
