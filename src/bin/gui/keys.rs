//! Traduction des touches GDK4 en noms de raccourcis g502-hub.
use gtk4::gdk;

pub fn gdk_key_name(keyval: gdk::Key) -> Option<String> {
    let name = keyval.name()?;
    let mapped = match name.as_str() {
        "Return" | "KP_Enter" => "enter",
        "Escape" => "esc",
        "BackSpace" => "backspace",
        "Tab" | "ISO_Left_Tab" => "tab",
        "space" => "space",
        "Up" => "up",
        "Down" => "down",
        "Left" => "left",
        "Right" => "right",
        "Home" => "home",
        "End" => "end",
        "Page_Up" => "pageup",
        "Page_Down" => "pagedown",
        "Insert" => "insert",
        "Delete" => "delete",
        "Control_L" | "Control_R" => "ctrl",
        "Shift_L" | "Shift_R" => "shift",
        "Alt_L" | "Alt_R" | "ISO_Level3_Shift" => "alt",
        "Super_L" | "Super_R" => "super",
        "Caps_Lock" => "capslock",
        "Print" => "printscreen",
        "Pause" => "pause",
        "minus" => "-",
        "equal" => "=",
        "bracketleft" => "[",
        "bracketright" => "]",
        "backslash" => "\\",
        "semicolon" => ";",
        "apostrophe" => "'",
        "grave" => "`",
        "comma" => ",",
        "period" => ".",
        "slash" => "/",
        s if s.starts_with('F') && s[1..].parse::<u8>().is_ok() => return Some(s.to_lowercase()),
        s if s.len() == 1 => return Some(s.to_lowercase()),
        _ => {
            if let Some(c) = keyval.to_unicode()
                && !c.is_control()
            {
                return Some(c.to_lowercase().to_string());
            }
            return None;
        }
    };
    Some(mapped.to_string())
}

pub fn gdk_key_combo(keyval: gdk::Key, state: gdk::ModifierType) -> Option<String> {
    let key = gdk_key_name(keyval)?;
    let is_mod = matches!(key.as_str(), "ctrl" | "shift" | "alt" | "super");
    let mut parts = Vec::new();
    if !is_mod {
        if state.contains(gdk::ModifierType::CONTROL_MASK) {
            parts.push("ctrl".into());
        }
        if state.contains(gdk::ModifierType::SHIFT_MASK) {
            parts.push("shift".into());
        }
        if state.contains(gdk::ModifierType::ALT_MASK) {
            parts.push("alt".into());
        }
        if state.contains(gdk::ModifierType::SUPER_MASK) {
            parts.push("super".into());
        }
    }
    parts.push(key);
    Some(parts.join("+"))
}
