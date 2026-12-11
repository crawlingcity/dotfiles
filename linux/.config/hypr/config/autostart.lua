-- Auto-start config
-- if you dont use UWSM add your auto start programs here, otherwise use XDG autostart https://wiki.archlinux.org/title/XDG_Autostart

hl.on("hyprland.start", function ()
    hl.exec_cmd("dbus-update-activation-environment --systemd --all")
    hl.exec_cmd("dms run")
    hl.exec_cmd("hyprshell run")
    hl.exec_cmd("xhost +SI:localuser:root")

    -- Session applications. Window rules place these on their assigned workspaces.
    hl.exec_cmd("uwsm app -- brave")
    hl.exec_cmd("uwsm app -- steam")
    hl.exec_cmd("uwsm app -- ghostty")

    -- Discord, Ladybird and T3 Code are launched and arranged by a separate
    -- process. Do not use hl.timer here: config reloads cancel pending timers.
    hl.exec_cmd(os.getenv("HOME") .. "/.config/hypr/scripts/session-apps.sh")
end)
