use crate::config::EffectiveConfig;
use crate::heroes::{HeroInfo, build_url};
use anyhow::{Context, Result, anyhow, bail};
use serde_json::{Value, json};
use std::io::{BufReader, Read, Write};
use std::net::{TcpListener, TcpStream};
use std::path::Path;
use std::process::{Child, Command, Stdio};
use std::thread;
use std::time::{Duration, Instant};

const HTTP_TIMEOUT: Duration = Duration::from_secs(6);
const DEVTOOLS_CONNECT_TIMEOUT: Duration = Duration::from_secs(8);
const DEVTOOLS_DOM_TIMEOUT: Duration = Duration::from_secs(18);
const DEVTOOLS_POLL_INTERVAL: Duration = Duration::from_millis(250);
const GENERIC_BUILDLOCKER_TITLE: &str =
    "Best Deadlock Builds | Item & Ability Guides | Buildlocker";

const EXTRACT_BUILD_ID_JS: &str = r#"(() => {
  const links = Array.from(document.querySelectorAll('a[href*="/builds/build/"]'));
  const target = links.find(a => /open build page/i.test(a.textContent || '')) || links[0];
  if (!target) return "";
  const href = target.getAttribute('href') || '';
  const m = href.match(/\/builds\/build\/(\d+)/);
  return m ? m[1] : "";
})()"#;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ResolvedBuild {
    pub id: String,
    pub name: Option<String>,
    pub source: &'static str,
    pub build_page_url: String,
}

impl ResolvedBuild {
    fn new(id: impl Into<String>, name: Option<String>, source: &'static str) -> Self {
        let id = id.into();
        let build_page_url = format!("https://buildlocker.gg/builds/build/{id}");
        Self {
            id,
            name,
            source,
            build_page_url,
        }
    }
}

/// Resolve the Deadlock build ID for `hero`:
/// 1. Explicit pinned ID in `[hero_build_ids]` config.
/// 2. Render the Buildlocker hero page in headless Ladybird (`--headless=manual --devtools`)
///    and extract the exact `"Open build page"` `/builds/build/<id>` link from the DOM.
/// 3. Optional Statlocker API (`X-API-Key`) if configured.
/// 4. Public `api.deadlock-api.com/v1/builds` fallback if headless rendering fails.
pub fn resolve_build_for_hero(hero: &HeroInfo, cfg: &EffectiveConfig) -> Result<ResolvedBuild> {
    if let Some(pinned) = cfg
        .hero_build_ids
        .get(&hero.key)
        .or_else(|| cfg.hero_build_ids.get(&hero.slug))
        .or_else(|| cfg.hero_build_ids.get(&hero.name.to_ascii_lowercase()))
    {
        let trimmed = pinned.trim();
        if !trimmed.is_empty() {
            return Ok(ResolvedBuild::new(trimmed, None, "config"));
        }
    }

    let hero_page_url = build_url(hero, &cfg.url_template, &cfg.hero_overrides);

    // Primary path: extract the exact "Open build page" ID directly from the rendered page
    // using Ladybird's built-in headless DevTools server.
    if is_ladybird_browser(&cfg.browser) && hero_page_url.contains("buildlocker.gg") {
        match fetch_id_via_ladybird_devtools(&cfg.browser, &hero_page_url) {
            Ok(id) => return Ok(ResolvedBuild::new(id, None, "buildlocker-page")),
            Err(err) => {
                eprintln!(
                    "[warn] Ladybird headless DOM lookup failed for {} ({err:#}); falling back",
                    hero.name
                );
            }
        }
    }

    let agent = ureq::AgentBuilder::new()
        .timeout_connect(HTTP_TIMEOUT)
        .timeout_read(HTTP_TIMEOUT)
        .user_agent(concat!("deadlock-builds/", env!("CARGO_PKG_VERSION")))
        .build();

    if let Some(api_key) = cfg.statlocker_api_key.as_deref().filter(|k| !k.is_empty()) {
        match fetch_buildlocker_recommended(&agent, &hero.slug, api_key) {
            Ok(build) => return Ok(build),
            Err(err) => {
                eprintln!(
                    "[warn] Buildlocker API lookup failed for {} ({err:#}); falling back to deadlock-api.com",
                    hero.name
                );
            }
        }
    }

    if hero.id == 0 {
        bail!(
            "cannot resolve build ID for unknown hero `{}` (hero_id=0)",
            hero.key
        );
    }

    fetch_deadlock_api_top_build(&agent, hero.id, &cfg.build_language)
}

fn is_ladybird_browser(browser: &Path) -> bool {
    browser
        .file_name()
        .and_then(|n| n.to_str())
        .is_some_and(|n| n.to_ascii_lowercase().contains("ladybird"))
}

struct ChildGuard(Child);

impl Drop for ChildGuard {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

struct RdpClient {
    reader: BufReader<TcpStream>,
    writer: TcpStream,
}

impl RdpClient {
    fn connect(port: u16, timeout: Duration) -> Result<Self> {
        let deadline = Instant::now() + timeout;
        let stream = loop {
            match TcpStream::connect(("127.0.0.1", port)) {
                Ok(s) => break s,
                Err(err) => {
                    if Instant::now() >= deadline {
                        return Err(err).context("timed out connecting to Ladybird devtools");
                    }
                    thread::sleep(Duration::from_millis(100));
                }
            }
        };
        stream.set_read_timeout(Some(Duration::from_secs(3)))?;
        stream.set_write_timeout(Some(Duration::from_secs(3)))?;
        let writer = stream.try_clone()?;
        let mut client = Self {
            reader: BufReader::new(stream),
            writer,
        };
        // Consume initial Firefox RDP root greeting packet.
        let _hello = client.recv_packet()?;
        Ok(client)
    }

    fn send_packet(&mut self, value: &Value) -> Result<()> {
        let body = serde_json::to_vec(value)?;
        let header = format!("{}:", body.len());
        self.writer.write_all(header.as_bytes())?;
        self.writer.write_all(&body)?;
        self.writer.flush()?;
        Ok(())
    }

    fn recv_packet(&mut self) -> Result<Value> {
        let mut len_bytes = Vec::with_capacity(16);
        let mut byte = [0u8; 1];
        loop {
            self.reader.read_exact(&mut byte)?;
            if byte[0] == b':' {
                break;
            }
            if !byte[0].is_ascii_digit() || len_bytes.len() >= 12 {
                bail!("malformed Firefox RDP packet length prefix");
            }
            len_bytes.push(byte[0]);
        }
        let len_str = std::str::from_utf8(&len_bytes)?;
        let len: usize = len_str.parse()?;
        let mut payload = vec![0u8; len];
        self.reader.read_exact(&mut payload)?;
        let val: Value = serde_json::from_slice(&payload)?;
        Ok(val)
    }

    fn recv_until<F>(&mut self, deadline: Instant, mut predicate: F) -> Result<Value>
    where
        F: FnMut(&Value) -> bool,
    {
        while Instant::now() < deadline {
            let pkt = self.recv_packet()?;
            if predicate(&pkt) {
                return Ok(pkt);
            }
        }
        bail!("timed out waiting for expected Ladybird devtools packet")
    }
}

fn allocate_ephemeral_port() -> Result<u16> {
    let listener = TcpListener::bind(("127.0.0.1", 0))?;
    Ok(listener.local_addr()?.port())
}

fn fetch_id_via_ladybird_devtools(ladybird: &Path, page_url: &str) -> Result<String> {
    let port = allocate_ephemeral_port()?;

    let child = Command::new(ladybird)
        .arg("--headless=manual")
        .arg("--temporary-profile")
        .arg(format!("--devtools={port}"))
        .arg(page_url)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .with_context(|| format!("failed to spawn headless Ladybird `{}`", ladybird.display()))?;
    let _guard = ChildGuard(child);

    let mut rdp = RdpClient::connect(port, DEVTOOLS_CONNECT_TIMEOUT)?;
    let deadline = Instant::now() + DEVTOOLS_DOM_TIMEOUT;
    // Wait briefly for the React hero page to hydrate before attaching the console actor;
    // attaching mid-navigation can leave us bound to a pre-hydration frame actor.
    let title_wait_deadline = Instant::now() + Duration::from_secs(6);

    let tab_actor = loop {
        if Instant::now() >= deadline {
            bail!("timed out waiting for Ladybird tab to navigate to {page_url}");
        }
        rdp.send_packet(&json!({ "to": "root", "type": "listTabs" }))?;
        let resp = rdp.recv_until(deadline, |pkt| {
            pkt.get("from").and_then(Value::as_str) == Some("root") && pkt.get("tabs").is_some()
        })?;
        if let Some(tabs) = resp.get("tabs").and_then(Value::as_array)
            && let Some(tab) = tabs.first()
            && let Some(url) = tab.get("url").and_then(Value::as_str)
            && url.starts_with("http")
            && let Some(actor) = tab.get("actor").and_then(Value::as_str)
        {
            let title = tab.get("title").and_then(Value::as_str).unwrap_or("").trim();
            let hydrated = !title.is_empty()
                && title != url
                && title != GENERIC_BUILDLOCKER_TITLE;
            if hydrated || Instant::now() >= title_wait_deadline {
                break actor.to_string();
            }
        }
        thread::sleep(Duration::from_millis(150));
    };

    // Attach watcher to obtain the frame's consoleActor.
    rdp.send_packet(&json!({ "to": tab_actor, "type": "getWatcher" }))?;
    let watcher_resp = rdp.recv_until(deadline, |pkt| {
        pkt.get("from").and_then(Value::as_str) == Some(tab_actor.as_str())
            && pkt.get("actor").is_some()
    })?;
    let watcher_actor = watcher_resp
        .get("actor")
        .and_then(Value::as_str)
        .ok_or_else(|| anyhow!("missing watcher actor"))?
        .to_string();

    rdp.send_packet(&json!({
        "to": watcher_actor,
        "type": "watchTargets",
        "targetType": "frame"
    }))?;

    let target_pkt = rdp.recv_until(deadline, |pkt| {
        pkt.get("type").and_then(Value::as_str) == Some("target-available-form")
    })?;
    let console_actor = target_pkt
        .pointer("/target/consoleActor")
        .and_then(Value::as_str)
        .ok_or_else(|| anyhow!("missing consoleActor on target"))?
        .to_string();

    // Poll the DOM until the React app renders the "Open build page" link.
    while Instant::now() < deadline {
        rdp.send_packet(&json!({
            "to": console_actor,
            "type": "evaluateJSAsync",
            "text": EXTRACT_BUILD_ID_JS
        }))?;

        let ack = match rdp.recv_until(deadline, |pkt| {
            pkt.get("from").and_then(Value::as_str) == Some(console_actor.as_str())
                && pkt.get("resultID").is_some()
        }) {
            Ok(pkt) => pkt,
            Err(_) => {
                thread::sleep(DEVTOOLS_POLL_INTERVAL);
                continue;
            }
        };
        let result_id = ack
            .get("resultID")
            .and_then(Value::as_str)
            .unwrap_or_default()
            .to_string();

        if let Ok(eval) = rdp.recv_until(deadline, |pkt| {
            pkt.get("type").and_then(Value::as_str) == Some("evaluationResult")
                && pkt.get("resultID").and_then(Value::as_str) == Some(result_id.as_str())
        }) && let Some(id) = eval.get("result").and_then(Value::as_str)
        {
            let trimmed = id.trim();
            if !trimmed.is_empty() && trimmed.bytes().all(|b| b.is_ascii_digit()) {
                return Ok(trimmed.to_string());
            }
        }

        thread::sleep(DEVTOOLS_POLL_INTERVAL);
    }

    bail!("timed out waiting for `Open build page` link on {page_url}")
}

fn fetch_buildlocker_recommended(
    agent: &ureq::Agent,
    slug: &str,
    api_key: &str,
) -> Result<ResolvedBuild> {
    let url = format!("https://buildlocker.gg/api/build/hero-page/{slug}");
    let json: Value = agent
        .get(&url)
        .set("X-API-Key", api_key)
        .call()
        .with_context(|| format!("GET {url} failed"))?
        .into_json()
        .context("failed to parse Buildlocker hero-page JSON")?;

    extract_buildlocker_build(&json)
        .context("could not find a build ID in Buildlocker hero-page response")
}

fn fetch_deadlock_api_top_build(
    agent: &ureq::Agent,
    hero_id: u32,
    build_language: &str,
) -> Result<ResolvedBuild> {
    let mut url = format!(
        "https://api.deadlock-api.com/v1/builds?hero_id={hero_id}&only_latest=true&sort_by=favorites&sort_direction=desc&limit=1"
    );
    if !build_language.trim().is_empty() {
        url.push_str("&build_language=");
        url.push_str(build_language.trim());
    }

    let json: Value = agent
        .get(&url)
        .call()
        .with_context(|| format!("GET {url} failed"))?
        .into_json()
        .context("failed to parse deadlock-api builds JSON")?;

    extract_deadlock_api_build(&json)
        .with_context(|| format!("no builds returned by deadlock-api.com for hero_id={hero_id}"))
}

fn extract_buildlocker_build(json: &Value) -> Option<ResolvedBuild> {
    let candidate_keys = [
        "recommendedBuild",
        "recommended_build",
        "featuredBuild",
        "featured_build",
        "topBuild",
        "top_build",
        "build",
    ];

    for key in candidate_keys {
        if let Some(obj) = json.get(key)
            && let Some(build) = parse_build_object(obj, "buildlocker-api")
        {
            return Some(build);
        }
    }

    for array_key in ["builds", "topBuilds", "top_builds", "recommendedBuilds"] {
        if let Some(first) = json
            .get(array_key)
            .and_then(|v| v.as_array())
            .and_then(|a| a.first())
            && let Some(build) = parse_build_object(first, "buildlocker-api")
        {
            return Some(build);
        }
    }

    parse_build_object(json, "buildlocker-api")
}

fn extract_deadlock_api_build(json: &Value) -> Option<ResolvedBuild> {
    let first = json.as_array()?.first()?;
    let hero_build = first.get("hero_build").unwrap_or(first);
    let id = value_to_id(hero_build.get("hero_build_id")?)?;
    let name = hero_build
        .get("name")
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_owned);
    Some(ResolvedBuild::new(id, name, "deadlock-api"))
}

fn parse_build_object(obj: &Value, source: &'static str) -> Option<ResolvedBuild> {
    let inner = obj.get("hero_build").unwrap_or(obj);
    let id = ["buildId", "build_id", "hero_build_id", "id"]
        .into_iter()
        .find_map(|k| inner.get(k).and_then(value_to_id))?;

    let name = ["name", "title", "buildName", "build_name"]
        .into_iter()
        .find_map(|k| inner.get(k).and_then(Value::as_str))
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_owned);

    Some(ResolvedBuild::new(id, name, source))
}

fn value_to_id(val: &Value) -> Option<String> {
    match val {
        Value::Number(n) => Some(n.to_string()),
        Value::String(s) => {
            let trimmed = s.trim();
            if trimmed.is_empty() {
                None
            } else {
                Some(trimmed.to_string())
            }
        }
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_deadlock_api_build_payload() {
        let payload = json!([
            {
                "hero_build": {
                    "hero_id": 67,
                    "hero_build_id": 387376,
                    "name": "Piggy`s Support Paige"
                },
                "num_favorites": 30350
            }
        ]);
        let build = extract_deadlock_api_build(&payload).expect("should parse build");
        assert_eq!(build.id, "387376");
        assert_eq!(build.name.as_deref(), Some("Piggy`s Support Paige"));
        assert_eq!(
            build.build_page_url,
            "https://buildlocker.gg/builds/build/387376"
        );
    }

    #[test]
    fn parses_buildlocker_recommended_payload() {
        let payload = json!({
            "recommendedBuild": {
                "buildId": 700254,
                "name": "Farinha - Dragon DPS"
            }
        });
        let build = extract_buildlocker_build(&payload).expect("should parse recommendedBuild");
        assert_eq!(build.id, "700254");
        assert_eq!(build.name.as_deref(), Some("Farinha - Dragon DPS"));
        assert_eq!(build.source, "buildlocker-api");
    }

    #[test]
    fn parses_buildlocker_builds_array_fallback() {
        let payload = json!({
            "builds": [
                { "build_id": "700254", "title": "Dragon DPS" }
            ]
        });
        let build = extract_buildlocker_build(&payload).expect("should parse builds[0]");
        assert_eq!(build.id, "700254");
        assert_eq!(build.name.as_deref(), Some("Dragon DPS"));
    }

    #[test]
    fn detects_ladybird_binary_names() {
        assert!(is_ladybird_browser(Path::new(
            "/home/crawling/.local/opt/ladybird/Ladybird.AppImage"
        )));
        assert!(is_ladybird_browser(Path::new("ladybird")));
        assert!(!is_ladybird_browser(Path::new("xdg-open")));
    }
}
