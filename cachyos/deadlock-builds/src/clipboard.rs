use anyhow::{Context, Result, bail};
use std::io::Write;
use std::path::PathBuf;
use std::process::{Command, Stdio};

/// Copy `text` to the system clipboard (Wayland `wl-copy` preferred, then X11 `xclip`/`xsel`).
pub fn copy_to_clipboard(text: &str, dry_run: bool) -> Result<()> {
    if dry_run {
        println!("[dry-run] would copy build ID to clipboard: {text}");
        return Ok(());
    }

    let wayland = std::env::var_os("WAYLAND_DISPLAY").is_some();

    if wayland
        && let Some(wl_copy) = find_in_path("wl-copy")
    {
        return copy_with_wl_copy(&wl_copy, text);
    }

    if let Some(wl_copy) = find_in_path("wl-copy") {
        return copy_with_wl_copy(&wl_copy, text);
    }

    if let Some(xclip) = find_in_path("xclip") {
        return copy_via_stdin(&xclip, &["-selection", "clipboard"], text);
    }

    if let Some(xsel) = find_in_path("xsel") {
        return copy_via_stdin(&xsel, &["--clipboard", "--input"], text);
    }

    bail!("no clipboard tool found (install `wl-copy` for Wayland or `xclip`/`xsel` for X11)");
}

fn copy_with_wl_copy(wl_copy: &PathBuf, text: &str) -> Result<()> {
    // Use `--trim-newline` and null stdio so the background Wayland clipboard owner
    // forked by wl-copy does not hold open pipe file descriptors.
    let status = Command::new(wl_copy)
        .args(["--trim-newline", "--", text])
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()
        .with_context(|| format!("failed to run {}", wl_copy.display()))?;

    if !status.success() {
        bail!("wl-copy exited with status {status}");
    }
    Ok(())
}

fn copy_via_stdin(bin: &PathBuf, args: &[&str], text: &str) -> Result<()> {
    let mut child = Command::new(bin)
        .args(args)
        .stdin(Stdio::piped())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .with_context(|| format!("failed to spawn {}", bin.display()))?;

    if let Some(mut stdin) = child.stdin.take() {
        stdin
            .write_all(text.as_bytes())
            .with_context(|| format!("failed writing clipboard text to {}", bin.display()))?;
    }

    let status = child
        .wait()
        .with_context(|| format!("failed waiting for {}", bin.display()))?;

    if !status.success() {
        bail!("{} exited with status {status}", bin.display());
    }
    Ok(())
}

fn find_in_path(binary: &str) -> Option<PathBuf> {
    let path_var = std::env::var_os("PATH")?;
    for dir in std::env::split_paths(&path_var) {
        let full = dir.join(binary);
        if full.is_file() {
            return Some(full);
        }
    }
    None
}
