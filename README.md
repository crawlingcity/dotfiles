# Dotfiles

Clone the repository with its private submodule:

```zsh
git clone --recurse-submodules <repository-url> ~/dotfiles
cd ~/dotfiles
```

Use GNU Stow for the regular dotfile packages:

`git clone https://github.com/LazyVim/starter ~/dotfiles/nvim/.config/nvim`

```zsh
stow --adopt -v nvim
```

Install both AeroSpace configurations:

```zsh
stow aerospace aerospace-fixed
```

Install the private 1Password SSH agent configuration:

```zsh
stow --dir=dotfiles-private --target="$PWD/.." 1password
chmod 600 "$PWD/../.config/1Password/ssh/agent.toml"
```

Install the private SSH host configuration:

```zsh
stow --dir=dotfiles-private --target="$PWD/.." ssh
```

Install the EurKEY keyboard layout:

```zsh
./eurkey/install.sh
```

See [eurkey/README.md](eurkey/README.md) for the required macOS logout and
input-source selection steps.

## Deadlock Builds Watcher (`cachyos` branch)

`cachyos/deadlock-builds` (on the `cachyos` branch) is a Rust companion watcher for Valve's **Deadlock**. It tails Deadlock's native `-condebug` `console.log`, opens the picked hero's **Buildlocker** page (`https://buildlocker.gg/builds/hero/<slug>`) in **Ladybird**, and copies the exact `"Open build page"` build ID to the Wayland clipboard (`wl-copy`) so you can paste it manually inside Deadlock.

1. In Steam → **Deadlock → Properties → General → Launch Options**, include:
   ```text
   -condebug -conclearlog
   ```
2. Build and install from the `cachyos` branch:
   ```zsh
   git checkout cachyos
   cd cachyos/deadlock-builds
   cargo build --release
   install -m 755 target/release/deadlock-builds ~/.local/bin/deadlock-builds
   ```
3. Enable the `systemd --user` service so it runs automatically whenever you log in and launch Deadlock:
   ```zsh
   cp contrib/deadlock-builds.service ~/.config/systemd/user/
   systemctl --user daemon-reload
   systemctl --user enable --now deadlock-builds.service
   ```
4. Test opening a hero page and copying its build ID:
   ```zsh
   deadlock-builds open paige
   journalctl --user -u deadlock-builds.service -f
   ```
