//! A key for the menu or for the next preset, alone or with Ctrl, Shift, Alt:
//! its name in the ini, and when it counts as pressed.

/// The keys by name that are no letter, digit or F key.
const KEYS: [(&str, i32); 7] =
    [("PAUSE", 0x13), ("INSERT", 0x2D), ("DELETE", 0x2E), ("HOME", 0x24), ("END", 0x23), ("PAGEUP", 0x21), ("PAGEDOWN", 0x22)];
const CTRL: i32 = 0x11;
const SHIFT: i32 = 0x10;
const ALT: i32 = 0x12;

/// The keys held with another.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Mods {
    pub ctrl: bool,
    pub shift: bool,
    pub alt: bool,
}

impl Mods {
    /// As `down` has them.
    pub fn read(down: impl Fn(i32) -> bool) -> Mods {
        Mods { ctrl: down(CTRL), shift: down(SHIFT), alt: down(ALT) }
    }

    /// All of `other` are among these.
    fn has(self, other: Mods) -> bool {
        (self.ctrl || !other.ctrl) && (self.shift || !other.shift) && (self.alt || !other.alt)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Hotkey {
    /// The virtual key.
    pub vk: i32,
    pub mods: Mods,
}

/// What opens the menu if nothing else is said.
pub const MENU: Hotkey = Hotkey::plain(0x70); // F1
/// What goes to the next preset.
pub const NEXT: Hotkey = Hotkey::plain(0x7A); // F11

/// The name of a key alone; none: it cannot be one of ours.
fn name(vk: i32) -> Option<String> {
    match vk {
        0x70..=0x87 => Some(format!("F{}", vk - 0x6F)),
        0x30..=0x39 | 0x41..=0x5A => Some(char::from(vk as u8).to_string()),
        _ => KEYS.iter().find(|(_, k)| *k == vk).map(|(n, _)| (*n).to_string()),
    }
}

/// Whether it is Ctrl, Shift or Alt, of either side.
pub fn is_modifier(vk: i32) -> bool {
    matches!(vk, 0x10..=0x12 | 0xA0..=0xA5)
}

impl Hotkey {
    pub const fn plain(vk: i32) -> Hotkey {
        Hotkey { vk, mods: Mods { ctrl: false, shift: false, alt: false } }
    }

    /// Whether it can be used. Enter, Esc, the Windows keys and the mouse's
    /// buttons have no name here; Alt+F4 closes the window, and Ctrl+Pause is
    /// another key to Windows.
    pub fn allowed(self) -> bool {
        name(self.vk).is_some() && !(self.vk == 0x73 && self.mods.alt) && !(self.vk == 0x13 && self.mods.ctrl)
    }

    /// The name in an ini; `none`: no key.
    pub fn parse(text: &str) -> Result<Option<Hotkey>, ()> {
        let text = text.trim().to_ascii_uppercase();
        if text.is_empty() || text == "NONE" {
            return Ok(None);
        }
        let mut parts: Vec<&str> = text.split('+').map(str::trim).collect();
        let last = parts.pop().unwrap_or_default();
        let mut mods = Mods::default();
        for p in parts {
            let to = match p {
                "CTRL" | "CONTROL" => &mut mods.ctrl,
                "SHIFT" => &mut mods.shift,
                "ALT" => &mut mods.alt,
                _ => return Err(()),
            };
            if std::mem::replace(to, true) {
                return Err(());
            }
        }
        let vk = (0..256).find(|k| name(*k).is_some_and(|n| n == last)).ok_or(())?;
        Some(Hotkey { vk, mods }).filter(|k| k.allowed()).map(Some).ok_or(())
    }

    /// Who else is known to use it.
    pub fn warning(self) -> Option<&'static str> {
        match self.vk {
            0x73 => Some("VISE uses F4 too"),
            0x72 => Some("Leonida Voices uses F3"),
            0x78 => Some("VODKA uses F9 too"),
            0x79 => Some("VODKA, LMB use F10"),
            0x30..=0x39 | 0x41..=0x5A if self.mods == Mods::default() => Some("the game uses it too"),
            _ => None,
        }
    }

    /// Whether it writes a letter or a digit.
    pub fn types(self) -> bool {
        matches!(self.vk, 0x30..=0x39 | 0x41..=0x5A) && !(self.mods.ctrl && !self.mods.alt)
    }

    /// Whether it is meant when its key goes down with `held`. More held than
    /// it asks for is no matter (one runs with Shift), unless that is `other`.
    pub fn meant(self, held: Mods, other: Option<Hotkey>) -> bool {
        let closer = |o: Hotkey| o.vk == self.vk && o.mods != self.mods && o.mods.has(self.mods) && held.has(o.mods);
        held.has(self.mods) && !other.is_some_and(closer)
    }
}

impl std::fmt::Display for Hotkey {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        for (on, name) in [(self.mods.ctrl, "Ctrl+"), (self.mods.shift, "Shift+"), (self.mods.alt, "Alt+")] {
            if on {
                f.write_str(name)?;
            }
        }
        f.write_str(&name(self.vk).unwrap_or_else(|| "?".into()))
    }
}

/// The name for the ini and for people; `none`: there is no key.
pub fn text(key: Option<Hotkey>) -> String {
    key.map_or("none".into(), |k| k.to_string())
}

/// Both, for the log and the report.
pub fn both(menu: Option<Hotkey>, next: Option<Hotkey>) -> String {
    format!("menu {}, next preset {}", text(menu), text(next))
}

#[cfg(test)]
mod tests {
    use super::*;

    const fn with(ctrl: bool, shift: bool, alt: bool) -> Mods {
        Mods { ctrl, shift, alt }
    }

    #[test]
    fn names_go_there_and_back() {
        assert_eq!(both(Some(MENU), Some(NEXT)), "menu F1, next preset F11");
        for vk in 0..256 {
            for m in 0..8 {
                let k = Hotkey { vk, mods: with(m & 1 != 0, m & 2 != 0, m & 4 != 0) };
                assert_eq!(Hotkey::parse(&k.to_string()), if k.allowed() { Ok(Some(k)) } else { Err(()) }, "{k}");
            }
        }
        let k = Hotkey { vk: 0x78, mods: with(true, true, false) };
        assert_eq!(k.to_string(), "Ctrl+Shift+F9");
        for same in ["ctrl+shift+f9", " Shift + CONTROL + F9 "] {
            assert_eq!(Hotkey::parse(same), Ok(Some(k)));
        }
        assert_eq!((Hotkey::parse("none"), Hotkey::parse(" ")), (Ok(None), Ok(None)));
        for bad in ["F0", "F25", "F01", "+F1", "F1+", "Ctrl", "Ctrl+Ctrl+F1", "Hyper+F1", "Esc", "Enter", "Return", "Win", "LWin+F1", "LBUTTON", "Mouse1", "Alt+F4", "Ctrl+Pause", "+", "?"] {
            assert_eq!(Hotkey::parse(bad), Err(()), "{bad}");
        }
        // Esc, Enter, the Windows keys, the mouse's buttons.
        for vk in [0x1B, 0x0D, 0x5B, 0x5C, 1, 2, 4, 5, 6, 0x10, 0x11, 0x12] {
            assert!(!Hotkey::plain(vk).allowed());
        }
    }

    #[test]
    fn keys_of_others_are_warned_of() {
        let of = |t: &str| Hotkey::parse(t).unwrap().unwrap().warning();
        assert!(of("F4").unwrap().contains("VISE") && of("F10").unwrap().contains("VODKA") && of("F9").unwrap().contains("VODKA"));
        assert!(of("K").is_some() && of("7").is_some());
        for fine in ["F1", "F11", "Ctrl+K", "Alt+7", "HOME"] {
            assert_eq!(of(fine), None, "{fine}");
        }
    }

    #[test]
    fn the_closer_one_is_meant() {
        let of = |t: &str| Hotkey::parse(t).unwrap().unwrap();
        let (f1, ctrl) = (of("F1"), of("Ctrl+F1"));
        assert!(f1.meant(with(false, true, false), Some(NEXT)), "as before: Shift is held to run");
        assert!(!ctrl.meant(Mods::default(), Some(f1)));
        let held = with(true, false, false);
        assert!(ctrl.meant(held, Some(f1)) && !f1.meant(held, Some(ctrl)), "never both");
        assert!(f1.meant(held, Some(of("Ctrl+F2"))) && f1.meant(held, Some(of("Ctrl+Alt+F1"))));
    }
}
