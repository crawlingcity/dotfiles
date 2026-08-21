local mainMod = "SUPER"
local noctCall = "noctalia msg "
local launchPrefix = "uwsm app -- " -- if you are not using UWSM, make this empty (e.g. "")

-- Disable Alt- and Meta-based compositor shortcuts while the focused window
-- is a fullscreen game, allowing the game to receive those key combinations.
local gameBinds = {}
local function gameBind(keys, dispatcher, opts)
    local bind = hl.bind(keys, dispatcher, opts)
    table.insert(gameBinds, bind)
    return bind
end
local altBind = gameBind

local function updateGameBinds()
    local window = hl.get_active_window()
    local fullscreenGame = window
        and window.content_type == "game"
        and window.fullscreen ~= 0
    for _, bind in ipairs(gameBinds) do bind:set_enabled(not fullscreenGame) end
end

---------------------------
---- WINDOW MANAGEMENT ----
---------------------------

-- Window manipulation
gameBind(mainMod .. " + Escape",      hl.dsp.exec_cmd("hyprctl kill"))
gameBind(mainMod .. " + Q",           hl.dsp.window.close())
altBind(mainMod .. " + ALT + Space", hl.dsp.window.float({ action = "toggle" }))
gameBind(mainMod .. " + D",           hl.dsp.window.fullscreen({ mode = 1 }))
gameBind(mainMod .. " + F",           hl.dsp.window.fullscreen())
gameBind(mainMod .. " + J",           hl.dsp.layout("togglesplit"))

-- Change focus
gameBind(mainMod .. " + Left",  hl.dsp.focus({ direction = "left" }))
gameBind(mainMod .. " + Right", hl.dsp.focus({ direction = "right" }))
gameBind(mainMod .. " + Up",    hl.dsp.focus({ direction = "up" }))
gameBind(mainMod .. " + Down",  hl.dsp.focus({ direction = "down" }))
altBind("ALT + Tab", hl.dsp.exec_cmd(noctCall .. "window-switcher"))

-- Move active window around workspaces & monitors
gameBind(mainMod .. " + SHIFT + Up",                   hl.dsp.window.move({ direction = "u" }))
gameBind(mainMod .. " + SHIFT + Right",                hl.dsp.window.move({ direction = "r" }))
gameBind(mainMod .. " + SHIFT + Left",                 hl.dsp.window.move({ direction = "l" }))
gameBind(mainMod .. " + SHIFT + Down",                 hl.dsp.window.move({ direction = "d" }))
gameBind(mainMod .. " + SHIFT + 1",                    hl.dsp.window.move({ monitor = MONITOR1 }))
gameBind(mainMod .. " + SHIFT + 2",                    hl.dsp.window.move({ monitor = MONITOR2 }))
gameBind(mainMod .. " + SHIFT + 3",                    hl.dsp.window.move({ monitor = MONITOR3 }))
gameBind(mainMod .. " + SHIFT + mouse_up",             hl.dsp.window.move({ monitor   = "-1" }))
gameBind(mainMod .. " + SHIFT + mouse_down",           hl.dsp.window.move({ monitor   = "+1" }))
gameBind(mainMod .. " + CONTROL + SHIFT + Right",      hl.dsp.window.move({ workspace = "m+1" }))
gameBind(mainMod .. " + CONTROL + SHIFT + Left",       hl.dsp.window.move({ workspace = "m-1" }))
gameBind(mainMod .. " + CONTROL + SHIFT + mouse_up",   hl.dsp.window.move({ workspace = "m-1" }))
gameBind(mainMod .. " + CONTROL + SHIFT + mouse_down", hl.dsp.window.move({ workspace = "m+1" }))
for i = 1, NUM_WPM do
    local key = i % 10
    gameBind(mainMod .. " + SHIFT + CONTROL + " .. key, hl.dsp.window.move({ workspace = "m~" .. i }))
end

-- Move & Resize with mouse
gameBind(mainMod .. " + mouse:272", hl.dsp.window.drag())
gameBind(mainMod .. " + mouse:273", hl.dsp.window.resize())

-- Zoom
local function zoomfunction(value)
    local zoomvalue = hl.get_config("cursor:zoom_factor")
    if (zoomvalue + value) > 3.0 then
        hl.config({ cursor = { zoom_factor = 3.0 } })
    elseif (zoomvalue + value) < 1.0 then
        hl.config({ cursor = { zoom_factor = 1.0 } })
    else
        hl.config({ cursor = { zoom_factor = zoomvalue + value } })
    end
end
gameBind(mainMod .. " + Minus", function() zoomfunction(-0.3) end, { repeating = true})
gameBind(mainMod .. " + Plus", function() zoomfunction(0.3) end, { repeating = true })

--# Zoom with keypad
gameBind(mainMod .. " + code:82", function() zoomfunction(-0.3) end, { repeating = true })
gameBind(mainMod .. " + code:86", function() zoomfunction(0.3) end, { repeating = true })


------------------
---- LAUNCHER ----
------------------

gameBind(mainMod .. " + Return",     hl.dsp.exec_cmd(launchPrefix .. TERMINAL))
gameBind(mainMod .. " + E",          hl.dsp.exec_cmd(launchPrefix .. FILE_MANAGER))
gameBind(mainMod .. " + T",          hl.dsp.exec_cmd(launchPrefix .. EDITOR))
gameBind(mainMod .. " + C",          hl.dsp.exec_cmd(launchPrefix .. CALCULATOR))
hl.bind("XF86Calculator",           hl.dsp.exec_cmd(launchPrefix .. CALCULATOR))
hl.bind("CONTROL + SHIFT + Escape", hl.dsp.exec_cmd(launchPrefix .. TERMINAL .. " -e btop"))
gameBind(mainMod .. " + Z",          hl.dsp.exec_cmd(noctCall .. "settings-toggle"))
gameBind(mainMod .. " + X",          hl.dsp.exec_cmd(noctCall .. "panel-toggle control-center"))
gameBind(mainMod .. " + Space",      hl.dsp.exec_cmd(noctCall .. "panel-toggle launcher"))
gameBind(mainMod .. " + period",     hl.dsp.exec_cmd(noctCall .. "panel-toggle launcher /emo"))
gameBind(mainMod .. " + L",          hl.dsp.exec_cmd(noctCall .. "session lock"))
altBind(mainMod .. " + ALT + C",    hl.dsp.exec_cmd(noctCall .. "panel-toggle session"))

---------------------------
---- HARDWARE CONTROLS ----
---------------------------

-- Audio
hl.bind("XF86AudioRaiseVolume", hl.dsp.exec_cmd(noctCall .. "volume-up"),   { locked = true, repeating = true })
hl.bind("XF86AudioLowerVolume", hl.dsp.exec_cmd(noctCall .. "volume-down"), { locked = true, repeating = true })
hl.bind("XF86AudioMute",        hl.dsp.exec_cmd(noctCall .. "volume-mute"), { locked = true })
hl.bind("XF86AudioMicMute",     hl.dsp.exec_cmd(noctCall .. "mic-mute"),    { locked = true })

-- Media
hl.bind("XF86AudioPlay",  hl.dsp.exec_cmd(noctCall .. "media toggle"),   { locked = true })
hl.bind("XF86AudioPause", hl.dsp.exec_cmd(noctCall .. "media toggle"),   { locked = true })
hl.bind("XF86AudioNext",  hl.dsp.exec_cmd(noctCall .. "media next"),     { locked = true })
hl.bind("XF86AudioPrev",  hl.dsp.exec_cmd(noctCall .. "media previous"), { locked = true })

-- Brightness
hl.bind("XF86MonBrightnessUp",   hl.dsp.exec_cmd(noctCall .. "brightness-up"),   { locked = true, repeating = true })
hl.bind("XF86MonBrightnessDown", hl.dsp.exec_cmd(noctCall .. "brightness-down"), { locked = true, repeating = true })

-------------------
---- UTILITIES ----
-------------------

-- Screen Capture
gameBind(mainMod .. " + P",     hl.dsp.exec_cmd("hyprpicker -a -n"))
hl.bind("Print",               hl.dsp.exec_cmd(noctCall .. "screenshot-region"))
gameBind(mainMod .. " + Print", hl.dsp.exec_cmd(noctCall .. "screenshot-fullscreen"))

-- Theming and Wallpaper
gameBind(mainMod .. " + SHIFT + W", hl.dsp.exec_cmd(noctCall .. "panel-toggle wallpaper"))

-- Clipboard
gameBind(mainMod .. " + V", hl.dsp.exec_cmd(noctCall .. "panel-toggle clipboard"))

-- Notifications
gameBind(mainMod .. " + A", hl.dsp.exec_cmd(noctCall .. "panel-toggle control-center notifications"))

-------------------------------
---- WORKSPACES & MONITORS ----
-------------------------------

-- Meta-based workspace controls
for i = 1, 6 do
    local workspace = i + 1 -- Workspace 1 is the gaming workspace.
    gameBind(mainMod .. " + " .. i,         hl.dsp.focus({ workspace = workspace }))
    gameBind(mainMod .. " + SHIFT + " .. i, hl.dsp.window.move({ workspace = workspace }))
end

-- Focus on workspace number
-- Absolute
for i = 1, NUM_WPM do
    local key = i % 10
    altBind(mainMod .. " + ALT + " .. key, hl.dsp.focus({ workspace = i + 1 }))
end
-- Relative
for i = 1, NUM_WPM do
    local key = i % 10
    gameBind(mainMod .. " + CONTROL + " .. key, hl.dsp.focus({ workspace = "m~" .. i }))
end

-- Move to adjacent workspaces and next empty on a given monitor
gameBind(mainMod .. " + CONTROL + Right",       hl.dsp.focus({ workspace = "m+1" }))
gameBind(mainMod .. " + CONTROL + Left",        hl.dsp.focus({ workspace = "m-1" }))
gameBind(mainMod .. " + CONTROL + Down",        hl.dsp.focus({ workspace = "emptym" }))

-- Scroll through existing workspaces & monitors
gameBind(mainMod .. " + mouse_down",           hl.dsp.focus({ workspace = "m-1" }))
gameBind(mainMod .. " + mouse_up",             hl.dsp.focus({ workspace = "m+1" }))
gameBind(mainMod .. " + CONTROL + mouse_up",   hl.dsp.focus({ workspace = "m-1" }))
gameBind(mainMod .. " + CONTROL + mouse_down", hl.dsp.focus({ workspace = "m+1" }))

-- Special workspace (scratchpad)
gameBind(mainMod .. " + SHIFT + S", hl.dsp.window.move({ workspace = "special" }))
gameBind(mainMod .. " + S",         hl.dsp.workspace.toggle_special())

hl.on("window.active", updateGameBinds)
hl.on("window.fullscreen", updateGameBinds)
hl.on("window.update_rules", updateGameBinds)
updateGameBinds()
