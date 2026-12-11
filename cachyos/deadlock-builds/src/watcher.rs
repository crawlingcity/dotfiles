use crate::builds::resolve_build_for_hero;
use crate::clipboard::copy_to_clipboard;
use crate::config::EffectiveConfig;
use crate::heroes::{HeroInfo, build_url};
use crate::launcher::{LaunchOptions, open_url};
use crate::parser::{HeroTrigger, LogParser};
use anyhow::Result;
use std::fs::{self, File};
use std::io::{Read, Seek, SeekFrom};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::thread;
use std::time::{Duration, Instant};

#[cfg(unix)]
use std::os::unix::fs::MetadataExt;

#[derive(Debug, Clone, Copy)]
pub struct WatchOptions {
    pub dry_run: bool,
    pub replay: bool,
    pub verbose: bool,
}

/// Open the hero's build page in Ladybird and copy the resolved build ID to the clipboard.
pub fn dispatch_hero(hero: &HeroInfo, cfg: &EffectiveConfig, dry_run: bool) {
    let hero_page_url = build_url(hero, &cfg.url_template, &cfg.hero_overrides);
    let launch_opts = LaunchOptions {
        reuse_tab: cfg.reuse_tab,
        devtools_port: cfg.devtools_port,
        dry_run,
    };

    if cfg.open_build_page {
        let resolved = match resolve_build_for_hero(hero, cfg) {
            Ok(b) => Some(b),
            Err(err) => {
                eprintln!("[warn] build lookup failed for {}: {err:#}", hero.name);
                None
            }
        };

        let target_url = resolved
            .as_ref()
            .map(|b| b.build_page_url.as_str())
            .unwrap_or(&hero_page_url);

        if let Err(err) = open_url(&cfg.browser, &cfg.browser_args, target_url, launch_opts) {
            eprintln!("[error] {err:#}");
        }

        if cfg.copy_build_id
            && let Some(build) = resolved
        {
            copy_resolved_build(&build, dry_run);
        }
        return;
    }

    // Launch/reuse browser tab immediately so it updates with zero network latency, then copy the build ID.
    if let Err(err) = open_url(&cfg.browser, &cfg.browser_args, &hero_page_url, launch_opts) {
        eprintln!("[error] {err:#}");
    }

    if cfg.copy_build_id {
        match resolve_build_for_hero(hero, cfg) {
            Ok(build) => copy_resolved_build(&build, dry_run),
            Err(err) => {
                eprintln!("[warn] build lookup failed for {}: {err:#}", hero.name);
            }
        }
    }
}

fn copy_resolved_build(build: &crate::builds::ResolvedBuild, dry_run: bool) {
    let label = build
        .name
        .as_deref()
        .map(|n| format!(" ({n})"))
        .unwrap_or_default();

    match copy_to_clipboard(&build.id, dry_run) {
        Ok(()) => {
            if !dry_run {
                println!(
                    "[clipboard] copied build ID {}{} [via {}] ({})",
                    build.id, label, build.source, build.build_page_url
                );
            } else {
                println!(
                    "[build] resolved ID {}{} [via {}] ({})",
                    build.id, label, build.source, build.build_page_url
                );
            }
        }
        Err(err) => {
            eprintln!("[error] failed to copy build ID {}: {err:#}", build.id);
        }
    }
}

pub fn run_watcher(
    cfg: &EffectiveConfig,
    opts: WatchOptions,
    running: Arc<AtomicBool>,
) -> Result<()> {
    let mut parser = LogParser::new(cfg.trigger);
    let mut last_pos: u64 = 0;
    #[cfg(unix)]
    let mut last_inode: Option<u64> = None;
    let mut pending = String::new();
    let mut initialized = false;
    let mut waiting_logged = false;
    let mut last_opened: Option<(String, Instant)> = None;
    let poll = Duration::from_millis(cfg.poll_interval_ms.max(50));
    let cooldown = Duration::from_secs(cfg.cooldown_secs);

    println!("deadlock-builds watching: {}", cfg.log_path.display());
    println!("  browser : {}", cfg.browser.display());
    println!("  template: {}", cfg.url_template);
    println!("  trigger : {:?}", cfg.trigger);
    println!(
        "  copy_id : {} (source: buildlocker page via Ladybird headless)",
        cfg.copy_build_id
    );
    println!(
        "  tab     : {}",
        if cfg.reuse_tab {
            format!("reuse existing tab (devtools port {})", cfg.devtools_port)
        } else {
            "open new tab".to_string()
        }
    );
    if cfg.open_build_page {
        println!("  target  : direct build page (/builds/build/<id>)");
    }
    if opts.dry_run {
        println!("  mode    : dry-run (will not launch browser or touch clipboard)");
    }

    while running.load(Ordering::SeqCst) {
        let meta = match fs::metadata(&cfg.log_path) {
            Ok(m) => m,
            Err(_) => {
                if initialized {
                    eprintln!("[watcher] console.log disappeared; resetting state and waiting...");
                    parser.reset();
                    initialized = false;
                    last_pos = 0;
                    #[cfg(unix)]
                    {
                        last_inode = None;
                    }
                    pending.clear();
                } else if !waiting_logged {
                    eprintln!(
                        "[watcher] waiting for {} (make sure Deadlock Steam Launch Options include: -condebug -conclearlog)",
                        cfg.log_path.display()
                    );
                    waiting_logged = true;
                }
                thread::sleep(poll);
                continue;
            }
        };

        let file_len = meta.len();
        #[cfg(unix)]
        let inode = Some(meta.ino());

        if !initialized {
            initialized = true;
            waiting_logged = false;
            #[cfg(unix)]
            {
                last_inode = inode;
            }
            if opts.replay {
                last_pos = 0;
                println!("[watcher] replaying existing console.log from start...");
            } else {
                last_pos = file_len;
                println!(
                    "[watcher] attached at EOF ({} bytes); waiting for next hero...",
                    last_pos
                );
            }
        }

        // Detect log truncation or replacement (e.g. Deadlock restarted with -conclearlog).
        let replaced = {
            #[cfg(unix)]
            {
                last_inode.is_some() && last_inode != inode
            }
            #[cfg(not(unix))]
            {
                false
            }
        };

        if replaced || file_len < last_pos {
            println!("[watcher] console.log truncated/rotated; resetting parser state");
            parser.reset();
            pending.clear();
            last_pos = 0;
            #[cfg(unix)]
            {
                last_inode = inode;
            }
        }

        if file_len > last_pos {
            match read_new_bytes(&cfg.log_path, last_pos) {
                Ok((chunk, new_pos)) => {
                    last_pos = new_pos;
                    pending.push_str(&chunk);

                    let complete_lines = drain_complete_lines(&mut pending);
                    for line in complete_lines {
                        if let Some(trigger) = parser.process_line(&line) {
                            handle_trigger(cfg, opts, &trigger, &mut last_opened, cooldown);
                        }
                    }
                }
                Err(err) => {
                    if opts.verbose {
                        eprintln!("[watcher] read error: {err}");
                    }
                }
            }
        }

        if opts.replay && last_pos >= file_len {
            // Drain any trailing line without newline during replay, then exit cleanly.
            if !pending.trim().is_empty() {
                let tail = std::mem::take(&mut pending);
                if let Some(trigger) = parser.process_line(&tail) {
                    handle_trigger(cfg, opts, &trigger, &mut last_opened, cooldown);
                }
            }
            break;
        }

        thread::sleep(poll);
    }

    Ok(())
}

fn handle_trigger(
    cfg: &EffectiveConfig,
    opts: WatchOptions,
    trigger: &HeroTrigger,
    last_opened: &mut Option<(String, Instant)>,
    cooldown: Duration,
) {
    if let Some((prev_key, prev_time)) = last_opened
        && prev_key == &trigger.hero.key
        && prev_time.elapsed() < cooldown
    {
        if opts.verbose {
            println!(
                "[watcher] skipping duplicate trigger for {} within cooldown",
                trigger.hero.name
            );
        }
        return;
    }

    let url = build_url(&trigger.hero, &cfg.url_template, &cfg.hero_overrides);
    println!(
        "[hero] {} ({}, phase={:?}, via={}) -> {}",
        trigger.hero.name, trigger.hero.key, trigger.phase, trigger.source, url
    );

    dispatch_hero(&trigger.hero, cfg, opts.dry_run);
    *last_opened = Some((trigger.hero.key.clone(), Instant::now()));
}

fn read_new_bytes(path: &std::path::Path, offset: u64) -> Result<(String, u64)> {
    let mut file = File::open(path)?;
    file.seek(SeekFrom::Start(offset))?;
    let mut buf = Vec::new();
    let n = file.read_to_end(&mut buf)?;
    let chunk = String::from_utf8_lossy(&buf).into_owned();
    Ok((chunk, offset + n as u64))
}

fn drain_complete_lines(pending: &mut String) -> Vec<String> {
    let mut lines = Vec::new();
    while let Some(idx) = pending.find('\n') {
        let mut line: String = pending.drain(..=idx).collect();
        if line.ends_with('\n') {
            line.pop();
        }
        if line.ends_with('\r') {
            line.pop();
        }
        lines.push(line);
    }
    lines
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;
    use tempfile::NamedTempFile;

    #[test]
    fn buffers_partial_lines_until_newline() {
        let mut pending = String::from("VMDL Camera Pose Success! models/heroes/");
        assert!(drain_complete_lines(&mut pending).is_empty());
        pending.push_str("inferno/inferno.vmdl\r\npartial_tail");
        let lines = drain_complete_lines(&mut pending);
        assert_eq!(
            lines,
            vec!["VMDL Camera Pose Success! models/heroes/inferno/inferno.vmdl"]
        );
        assert_eq!(pending, "partial_tail");
    }

    #[test]
    fn replay_processes_temp_console_log_end_to_end() {
        let mut tmp = NamedTempFile::new().unwrap();
        writeln!(tmp, r#"[Client] CL:  Connected to '162.254.192.10:27015'"#).unwrap();
        writeln!(tmp, r#"[Client] Map: "dl_midtown""#).unwrap();
        writeln!(
            tmp,
            "VMDL Camera Pose Success! models/heroes/digger/digger.vmdl"
        )
        .unwrap();
        tmp.flush().unwrap();

        let mut pinned = std::collections::HashMap::new();
        pinned.insert("hero_krill".to_string(), "123456".to_string());

        let cfg = EffectiveConfig {
            url_template: crate::config::BUILDLOCKER_TEMPLATE.to_string(),
            browser: std::path::PathBuf::from("true"),
            browser_args: Vec::new(),
            log_path: tmp.path().to_path_buf(),
            trigger: crate::parser::TriggerMode::Match,
            poll_interval_ms: 50,
            cooldown_secs: 2,
            copy_build_id: true,
            open_build_page: false,
            reuse_tab: true,
            devtools_port: crate::config::DEFAULT_DEVTOOLS_PORT,
            build_language: "English".to_string(),
            statlocker_api_key: None,
            hero_overrides: Default::default(),
            hero_build_ids: pinned,
        };

        let running = Arc::new(AtomicBool::new(true));
        run_watcher(
            &cfg,
            WatchOptions {
                dry_run: true,
                replay: true,
                verbose: true,
            },
            running,
        )
        .unwrap();
    }
}
