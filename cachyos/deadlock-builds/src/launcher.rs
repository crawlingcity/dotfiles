use anyhow::{Context, Result};
use std::path::Path;
use std::process::{Command, Stdio};

pub fn open_url(browser: &Path, browser_args: &[String], url: &str, dry_run: bool) -> Result<()> {
    if dry_run {
        println!(
            "[dry-run] would run: {} {}{}",
            browser.display(),
            if browser_args.is_empty() {
                String::new()
            } else {
                format!("{} ", browser_args.join(" "))
            },
            url
        );
        return Ok(());
    }

    let mut cmd = Command::new(browser);
    cmd.args(browser_args)
        .arg(url)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null());

    cmd.spawn()
        .with_context(|| format!("failed to launch browser `{}` for {}", browser.display(), url))?;

    Ok(())
}
