-- Input configuration

hl.config({
    input = {
        kb_layout = "eu",
        -- sensitivity = -0.25,
        accel_profile = "flat",
    },
    -- Use software cursors while testing RX 9070 XT multi-monitor GPU failures.
    cursor = {
        no_hardware_cursors = 1,
    },
})

hl.gesture({ fingers = 4, direction = "horizontal", action = "workspace" })
hl.gesture({ fingers = 3, direction = "down",       action = "close" })
hl.gesture({ fingers = 3, direction = "up",         action = "fullscreen" })
hl.gesture({ fingers = 3, direction = "left",       action = "float" })
