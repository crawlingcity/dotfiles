use crate::builds::is_ladybird_browser;
use crate::rdp::RdpClient;
use anyhow::{Context, Result};
use serde_json::{Value, json};
use std::path::Path;
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

#[derive(Debug, Clone, Copy)]
pub struct LaunchOptions {
    pub reuse_tab: bool,
    pub devtools_port: u16,
    pub dry_run: bool,
}

pub fn open_url(
    browser: &Path,
    browser_args: &[String],
    url: &str,
    opts: LaunchOptions,
) -> Result<()> {
    if opts.reuse_tab && is_ladybird_browser(browser) {
        match try_reuse_ladybird_tab(opts.devtools_port, url, opts.dry_run) {
            Ok(true) => return Ok(()),
            Ok(false) => {}
            Err(_) => {
                // DevTools port not listening (e.g. Ladybird not running or started without --devtools).
                // Fall through to launching Ladybird normally.
            }
        }
    }

    let mut args: Vec<String> = browser_args.to_vec();
    if opts.reuse_tab
        && is_ladybird_browser(browser)
        && !args.iter().any(|a| a.starts_with("--devtools"))
    {
        args.push(format!("--devtools={}", opts.devtools_port));
    }

    if opts.dry_run {
        println!(
            "[dry-run] would run: {} {}{}",
            browser.display(),
            if args.is_empty() {
                String::new()
            } else {
                format!("{} ", args.join(" "))
            },
            url
        );
        return Ok(());
    }

    let mut cmd = Command::new(browser);
    cmd.args(&args)
        .arg(url)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null());

    cmd.spawn()
        .with_context(|| format!("failed to launch browser `{}` for {}", browser.display(), url))?;

    Ok(())
}

/// Attempt to navigate an existing matching tab in a running Ladybird instance (`--devtools=<port>`).
/// Returns `Ok(true)` if an existing tab was found and reused, `Ok(false)` if no matching tab is open.
pub fn try_reuse_ladybird_tab(devtools_port: u16, target_url: &str, dry_run: bool) -> Result<bool> {
    let mut rdp = RdpClient::connect_once(devtools_port, Duration::from_secs(2))?;
    let deadline = Instant::now() + Duration::from_secs(3);

    rdp.send_packet(&json!({ "to": "root", "type": "listTabs" }))?;
    let resp = rdp.recv_until(deadline, |pkt| {
        pkt.get("from").and_then(Value::as_str) == Some("root") && pkt.get("tabs").is_some()
    })?;

    let tabs = match resp.get("tabs").and_then(Value::as_array) {
        Some(t) => t,
        None => return Ok(false),
    };

    let Some((actor, current_url)) = find_reusable_tab(tabs, target_url) else {
        return Ok(false);
    };

    if dry_run {
        println!(
            "[dry-run] would reuse Ladybird tab ({current_url}) -> {target_url}"
        );
        return Ok(true);
    }

    rdp.send_packet(&json!({
        "to": actor,
        "type": "navigateTo",
        "url": target_url
    }))?;
    let _ = rdp.recv_until(deadline, |pkt| {
        pkt.get("from").and_then(Value::as_str) == Some(actor.as_str())
    });

    println!("[browser] reused Ladybird tab ({current_url}) -> {target_url}");
    Ok(true)
}

fn url_host(url: &str) -> Option<&str> {
    let after_scheme = url
        .strip_prefix("https://")
        .or_else(|| url.strip_prefix("http://"))?;
    let host = after_scheme.split('/').next()?;
    let host = host.split(':').next()?;
    if host.is_empty() { None } else { Some(host) }
}

fn find_reusable_tab(tabs: &[Value], target_url: &str) -> Option<(String, String)> {
    let target_host = url_host(target_url)?;

    // Prefer a tab already on `/builds/` or `/heroes/` on the target host, then any tab on the target host.
    let mut fallback: Option<(String, String)> = None;
    for tab in tabs {
        let Some(actor) = tab.get("actor").and_then(Value::as_str) else {
            continue;
        };
        let Some(url) = tab.get("url").and_then(Value::as_str) else {
            continue;
        };
        if url_host(url) == Some(target_host) {
            if url.contains("/builds/") || url.contains("/heroes/") {
                return Some((actor.to_string(), url.to_string()));
            }
            if fallback.is_none() {
                fallback = Some((actor.to_string(), url.to_string()));
            }
        }
    }
    fallback
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn finds_existing_buildlocker_tab_over_other_tabs() {
        let tabs = vec![
            json!({ "actor": "tab1", "url": "https://github.com/crawlingcity/dotfiles" }),
            json!({ "actor": "tab2", "url": "https://buildlocker.gg/builds/hero/paige" }),
            json!({ "actor": "tab3", "url": "https://example.com" }),
        ];
        let matched = find_reusable_tab(&tabs, "https://buildlocker.gg/builds/hero/infernus")
            .expect("should match buildlocker tab");
        assert_eq!(matched.0, "tab2");
        assert_eq!(matched.1, "https://buildlocker.gg/builds/hero/paige");
    }

    #[test]
    fn returns_none_when_no_matching_host_tab_is_open() {
        let tabs = vec![
            json!({ "actor": "tab1", "url": "https://github.com/crawlingcity/dotfiles" }),
            json!({ "actor": "tab2", "url": "https://example.com" }),
        ];
        assert!(find_reusable_tab(&tabs, "https://buildlocker.gg/builds/hero/paige").is_none());
    }
}
