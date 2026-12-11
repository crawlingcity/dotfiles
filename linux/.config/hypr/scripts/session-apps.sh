#!/usr/bin/env bash
# Launch and arrange login apps. This runs as its own process, not as an
# hl.timer: a config reload (DMS rewrites dms/colors.lua at login) cancels
# every pending Lua timer, which used to drop these launches silently.
set -u

# Print the address of the first window of a class, waiting up to $2 seconds.
wait_for() {
    local class=$1 tries=$(( ${2:-60} * 2 )) addr
    while (( tries-- > 0 )); do
        addr=$(hyprctl -j clients | jq -r --arg c "$class" \
            'first(.[] | select(.class == $c) | .address) // empty')
        [[ -n $addr ]] && { printf '%s\n' "$addr"; return 0; }
        sleep 0.5
    done
    echo "session-apps: no $class window after ${2:-60}s" >&2
    return 1
}

dsp() { hyprctl eval "hl.dispatch(hl.dsp.$1)" >/dev/null; }

# Brave (top) and Discord (bottom) on desktop 5. Window rules pick the workspace.
if brave=$(wait_for brave-browser 10); then
    dsp "focus({ window = 'address:$brave' })"
    dsp "layout('preselect d')"
fi
uwsm app -- discord &

# Ladybird (top) and T3 Code (bottom), tiled on desktop 4 (internal workspace 5).
uwsm app -- org.ladybird.Ladybird.desktop &
uwsm app -- t3code.desktop &
ladybird=$(wait_for org.ladybird.Ladybird) || exit 1
t3code=$(wait_for com.t3tools.T3Code) || exit 1

dsp "window.move({ window = 'address:$ladybird', workspace = '5', follow = false })"
dsp "focus({ window = 'address:$ladybird' })"
dsp "layout('preselect d')"
dsp "window.move({ window = 'address:$t3code', workspace = '5', follow = false })"
dsp "focus({ window = 'address:$t3code' })"
# Ladybird gets slightly more height than T3 Code (1342 vs 1144 px).
dsp "layout('splitratio 1.08 exact')"
