mod builds;
mod clipboard;
mod config;
mod heroes;
mod launcher;
mod parser;
mod rdp;
mod watcher;

use anyhow::{Context, Result};
use clap::{Args, Parser, Subcommand};
use config::{
    DEFAULT_DEVTOOLS_PORT, EffectiveConfig, SitePreset, TriggerSetting, default_config_path,
    default_config_toml, detect_browser_path, detect_console_log_path, load_file_config,
};
use heroes::{all_heroes, build_url, resolve_hero};
use std::fs;
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use watcher::{WatchOptions, dispatch_hero, run_watcher};

#[derive(Debug, Parser)]
#[command(
    name = "deadlock-builds",
    version,
    about = "Watch Deadlock console.log (-condebug), open the hero's Buildlocker page in Ladybird, and copy the build ID to clipboard"
)]
struct Cli {
    /// Path to config.toml (defaults to ~/.config/deadlock-builds/config.toml)
    #[arg(long, global = true)]
    config: Option<PathBuf>,

    /// Built-in build site preset (buildlocker [default] or statlocker)
    #[arg(long, value_enum, global = true)]
    site: Option<SitePreset>,

    /// Custom URL template, e.g. "https://buildlocker.gg/builds/hero/{slug}"
    #[arg(long, global = true)]
    url_template: Option<String>,

    /// Browser executable path (defaults to Ladybird AppImage / ladybird in PATH)
    #[arg(long, global = true)]
    browser: Option<PathBuf>,

    /// Extra argument(s) passed to the browser before the URL (repeatable)
    #[arg(long = "browser-arg", global = true)]
    browser_args: Vec<String>,

    /// Path to Deadlock's console.log (auto-detected from Steam libraryfolders.vdf)
    #[arg(long, global = true)]
    log_path: Option<PathBuf>,

    /// When to trigger: `match` (once per match + sandbox swaps) or `all` (also hideout swaps)
    #[arg(long, value_enum, global = true)]
    trigger: Option<TriggerSetting>,

    /// Open https://buildlocker.gg/builds/build/<id> directly instead of the hero overview page
    #[arg(long, global = true)]
    open_build_page: bool,

    /// Always open a new browser tab instead of reusing an existing Buildlocker tab
    #[arg(long, global = true)]
    new_tab: bool,

    /// Localhost port for Ladybird's --devtools server (used for reusing the same tab)
    #[arg(long, global = true)]
    devtools_port: Option<u16>,

    /// Skip fetching/copying the build ID to clipboard
    #[arg(long, global = true)]
    no_copy: bool,

    /// Statlocker/Buildlocker X-API-Key (also read from STATLOCKER_API_KEY env var)
    #[arg(long, env = "STATLOCKER_API_KEY", hide_env_values = true, global = true)]
    statlocker_api_key: Option<String>,

    /// Print actions instead of launching the browser or modifying the clipboard
    #[arg(long, global = true)]
    dry_run: bool,

    #[command(subcommand)]
    command: Option<Commands>,
}

#[derive(Debug, Subcommand)]
enum Commands {
    /// Tail Deadlock's console.log and open builds in Ladybird (default command)
    Watch(WatchArgs),
    /// Open a specific hero's build page and copy its build ID immediately (for testing)
    Open {
        /// Hero name, slug, or internal key (e.g. "paige", "Mo & Krill", "hero_krill")
        hero: String,
    },
    /// List all known Deadlock heroes and their resolved URLs
    Heroes,
    /// Write a documented default config file to ~/.config/deadlock-builds/config.toml
    InitConfig {
        /// Overwrite existing config file
        #[arg(long)]
        force: bool,
    },
}

#[derive(Debug, Default, Args)]
struct WatchArgs {
    /// Read an existing console.log from the beginning and exit (useful for testing)
    #[arg(long)]
    replay: bool,

    /// Verbose watcher diagnostics
    #[arg(short, long)]
    verbose: bool,
}

fn resolve_effective_config(cli: &Cli) -> Result<EffectiveConfig> {
    let config_path = cli.config.clone().unwrap_or_else(default_config_path);
    let file_cfg = load_file_config(&config_path)?;

    let site = cli.site.or(file_cfg.site).unwrap_or(SitePreset::Buildlocker);
    let url_template = cli
        .url_template
        .clone()
        .or_else(|| {
            if cli.site.is_some() {
                Some(site.url_template().to_string())
            } else {
                file_cfg.url_template.clone()
            }
        })
        .unwrap_or_else(|| site.url_template().to_string());

    let browser = cli
        .browser
        .clone()
        .or(file_cfg.browser)
        .unwrap_or_else(detect_browser_path);

    let browser_args = if !cli.browser_args.is_empty() {
        cli.browser_args.clone()
    } else {
        file_cfg.browser_args.unwrap_or_default()
    };

    let log_path = cli
        .log_path
        .clone()
        .or(file_cfg.log_path)
        .unwrap_or_else(detect_console_log_path);

    let trigger = cli
        .trigger
        .or(file_cfg.trigger)
        .unwrap_or(TriggerSetting::Match)
        .into();

    let copy_build_id = if cli.no_copy {
        false
    } else {
        file_cfg.copy_build_id.unwrap_or(true)
    };

    let open_build_page = cli.open_build_page || file_cfg.open_build_page.unwrap_or(false);
    let reuse_tab = if cli.new_tab {
        false
    } else {
        file_cfg.reuse_tab.unwrap_or(true)
    };
    let devtools_port = cli
        .devtools_port
        .or(file_cfg.devtools_port)
        .unwrap_or(DEFAULT_DEVTOOLS_PORT);
    let build_language = file_cfg
        .build_language
        .unwrap_or_else(|| "English".to_string());
    let statlocker_api_key = cli
        .statlocker_api_key
        .clone()
        .or(file_cfg.statlocker_api_key)
        .filter(|s| !s.trim().is_empty());

    Ok(EffectiveConfig {
        url_template,
        browser,
        browser_args,
        log_path,
        trigger,
        poll_interval_ms: file_cfg.poll_interval_ms.unwrap_or(250),
        cooldown_secs: file_cfg.cooldown_secs.unwrap_or(2),
        copy_build_id,
        open_build_page,
        reuse_tab,
        devtools_port,
        build_language,
        statlocker_api_key,
        hero_overrides: file_cfg.hero_overrides,
        hero_build_ids: file_cfg.hero_build_ids,
    })
}

fn main() -> Result<()> {
    let cli = Cli::parse();

    match &cli.command {
        Some(Commands::InitConfig { force }) => {
            let path = cli.config.clone().unwrap_or_else(default_config_path);
            if path.exists() && !force {
                anyhow::bail!(
                    "config already exists at {} (pass --force to overwrite)",
                    path.display()
                );
            }
            if let Some(parent) = path.parent() {
                fs::create_dir_all(parent).with_context(|| {
                    format!("failed to create config directory {}", parent.display())
                })?;
            }
            fs::write(&path, default_config_toml())
                .with_context(|| format!("failed to write {}", path.display()))?;
            println!("Wrote config to {}", path.display());
            Ok(())
        }
        Some(Commands::Heroes) => {
            use std::io::{self, Write};
            let cfg = resolve_effective_config(&cli)?;
            let mut out = io::stdout().lock();
            for hero in all_heroes() {
                let url = build_url(&hero, &cfg.url_template, &cfg.hero_overrides);
                if let Err(err) = writeln!(out, "{:<15} {:<18} {}", hero.name, hero.key, url) {
                    if err.kind() == io::ErrorKind::BrokenPipe {
                        break;
                    }
                    return Err(err.into());
                }
            }
            Ok(())
        }
        Some(Commands::Open { hero }) => {
            let cfg = resolve_effective_config(&cli)?;
            let info = resolve_hero(hero);
            let url = build_url(&info, &cfg.url_template, &cfg.hero_overrides);
            println!("Opening {} ({}) -> {}", info.name, info.key, url);
            dispatch_hero(&info, &cfg, cli.dry_run);
            Ok(())
        }
        Some(Commands::Watch(args)) => {
            let cfg = resolve_effective_config(&cli)?;
            run_watch_command(&cfg, cli.dry_run, args)
        }
        None => {
            let cfg = resolve_effective_config(&cli)?;
            run_watch_command(&cfg, cli.dry_run, &WatchArgs::default())
        }
    }
}

fn run_watch_command(cfg: &EffectiveConfig, dry_run: bool, args: &WatchArgs) -> Result<()> {
    let running = Arc::new(AtomicBool::new(true));
    let signal_flag = Arc::clone(&running);
    ctrlc::set_handler(move || {
        signal_flag.store(false, Ordering::SeqCst);
    })
    .context("failed to install Ctrl+C handler")?;

    run_watcher(
        cfg,
        WatchOptions {
            dry_run,
            replay: args.replay,
            verbose: args.verbose,
        },
        running,
    )
}
