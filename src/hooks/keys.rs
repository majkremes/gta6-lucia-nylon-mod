//! A key, while the game has the keyboard. Only asked for: nothing is hooked,
//! and the game gets it as always.

use windows::Win32::System::Threading::GetCurrentProcessId;
use windows::Win32::UI::Input::KeyboardAndMouse::GetAsyncKeyState;
use windows::Win32::UI::WindowsAndMessaging::GetWindowThreadProcessId;

use crate::hotkey::{Hotkey, Mods};

/// Tells of a press once.
#[derive(Default)]
pub struct Key {
    /// Of which key.
    of: Option<Hotkey>,
    down: bool,
}

impl Key {
    /// Whether `key` went down since the last time. `other`: the mod's other
    /// key, which may be this one with more held.
    pub fn pressed(&mut self, key: Option<Hotkey>, other: Option<Hotkey>) -> bool {
        // SAFETY: questions to the system without pointers of ours, but for a
        // number to fill in.
        let down = |vk: i32| unsafe { GetAsyncKeyState(vk) } < 0;
        let ours = || unsafe {
            let mut process = 0;
            GetWindowThreadProcessId(super::input::front(), Some(&mut process));
            process == GetCurrentProcessId()
        };
        self.step(key, other, |vk| down(vk) && ours(), down)
    }

    fn step(&mut self, key: Option<Hotkey>, other: Option<Hotkey>, down: impl Fn(i32) -> bool, held: impl Fn(i32) -> bool) -> bool {
        let now = key.is_some_and(|k| down(k.vk));
        // (Just chosen in the menu, it is still held from that: no press.)
        let new = self.of.is_some() && self.of != key;
        self.of = key;
        let was = std::mem::replace(&mut self.down, now) || new;
        now && !was && key.is_some_and(|k| k.meant(Mods::read(held), other))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_press_is_told_once_and_of_the_key_that_is_set() {
        let of = |t: &str| Hotkey::parse(t).unwrap();
        let mut k = Key::default();
        let mut step = |key: &str, down: &[i32]| k.step(of(key), of("Ctrl+F1"), |v| down.contains(&v), |v| down.contains(&v));
        assert!(!step("F1", &[]));
        assert!(step("F1", &[0x70]) && !step("F1", &[0x70]) && !step("F1", &[]));
        assert!(step("F1", &[0x70, 0x10]) && !step("F1", &[]), "with Shift held, as ever");
        assert!(!step("F1", &[0x70, 0x11]) && !step("F1", &[0x70]) && !step("F1", &[]), "that was the other");
        // Changed while it is down.
        assert!(!step("F2", &[0x71]) && !step("F2", &[0x71]) && !step("F2", &[]) && step("F2", &[0x71]));
        assert!(!step("F2", &[]) && !step("none", &[0x71]));
    }
}
