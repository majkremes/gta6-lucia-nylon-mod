//! Changes in the text of `LuciaNylon.ini` that leave the rest of it as it is:
//! comments, order, unknown keys, line ends and encoding.

use std::path::Path;

/// How the file's bytes were a text.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Coding {
    Utf8 { mark: bool },
    Utf16,
    /// Each byte a character: a Windows code page. What is not touched goes
    /// back as it was, whichever it is.
    Bytes,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Ini {
    /// The lines, each with its end.
    lines: Vec<String>,
    coding: Coding,
}

/// What a line is.
enum Line<'a> {
    Section(&'a str),
    Key(&'a str),
    Other,
}

fn line(raw: &str) -> Line<'_> {
    let l = raw.trim_start_matches('\u{feff}').split(['#', ';']).next().unwrap_or("").trim();
    if let Some(name) = l.strip_prefix('[').and_then(|l| l.strip_suffix(']')) {
        return Line::Section(name.trim());
    }
    // (A colour begins with a `#`.)
    match raw.split_once('=') {
        Some((key, _)) if !key.contains(['#', ';']) => Line::Key(key.trim()),
        _ => Line::Other,
    }
}

impl Ini {
    pub fn parse(bytes: &[u8]) -> Ini {
        let (text, coding) = if let Some(wide) = bytes.strip_prefix(&[0xFF, 0xFE]) {
            let units = wide.chunks_exact(2).map(|u| u16::from_le_bytes([u[0], u[1]]));
            (char::decode_utf16(units).map(|c| c.unwrap_or('\u{fffd}')).collect(), Coding::Utf16)
        } else {
            match std::str::from_utf8(bytes) {
                Ok(t) => match t.strip_prefix('\u{feff}') {
                    Some(t) => (t.to_string(), Coding::Utf8 { mark: true }),
                    None => (t.to_string(), Coding::Utf8 { mark: false }),
                },
                Err(_) => (bytes.iter().map(|b| char::from(*b)).collect(), Coding::Bytes),
            }
        };
        Ini { lines: text.split_inclusive('\n').map(String::from).collect(), coding }
    }

    pub fn read(path: &Path) -> std::io::Result<Ini> {
        Ok(Ini::parse(&std::fs::read(path)?))
    }

    pub fn text(&self) -> String {
        self.lines.concat()
    }

    /// The file's bytes, in the encoding it had.
    pub fn bytes(&self) -> Result<Vec<u8>, String> {
        let text = self.text();
        match self.coding {
            Coding::Utf8 { mark } => Ok([if mark { &b"\xEF\xBB\xBF"[..] } else { b"" }, text.as_bytes()].concat()),
            Coding::Utf16 => Ok([vec![0xFF, 0xFE], text.encode_utf16().flat_map(u16::to_le_bytes).collect()].concat()),
            Coding::Bytes => {
                let one = |c: char| u8::try_from(u32::from(c)).map_err(|_| format!("LuciaNylon.ini has an encoding without the letter {c}"));
                text.chars().map(one).collect()
            }
        }
    }

    /// With the line ends of Windows.
    pub fn windows_lines(mut self) -> Ini {
        for l in &mut self.lines {
            if l.ends_with('\n') && !l.ends_with("\r\n") {
                l.insert(l.len() - 1, '\r');
            }
        }
        self
    }

    /// Whether there is such a section.
    pub fn has(&self, section: &str) -> bool {
        !self.sections(section).is_empty()
    }

    fn end(&self) -> &'static str {
        if self.lines.first().is_none_or(|l| l.ends_with("\r\n")) { "\r\n" } else { "\n" }
    }

    /// Where the sections named `name` begin, and the line behind each.
    fn sections(&self, name: &str) -> Vec<(usize, usize)> {
        let heads: Vec<(usize, bool)> = self
            .lines
            .iter()
            .enumerate()
            .filter_map(|(i, l)| if let Line::Section(n) = line(l) { Some((i, same(n, name))) } else { None })
            .collect();
        let end = |k: usize| heads.get(k + 1).map_or(self.lines.len(), |h| h.0);
        heads.iter().enumerate().filter(|(_, h)| h.1).map(|(k, h)| (h.0, end(k))).collect()
    }

    /// The line behind the last setting of the section at `from` (or its head).
    fn behind(&self, (from, to): (usize, usize)) -> usize {
        (from + 1..to).rev().find(|&i| matches!(line(&self.lines[i]), Line::Key(_))).unwrap_or(from) + 1
    }

    /// (A last line without an end gets one before something follows it.)
    fn insert(&mut self, at: usize, text: String) {
        let end = self.end();
        if let Some(l) = at.checked_sub(1).and_then(|i| self.lines.get_mut(i))
            && !l.ends_with('\n')
        {
            l.push_str(end);
        }
        self.lines.insert(at, text + end);
    }

    /// Sets `key` in `[section]`: in its line if it has one (the last, which
    /// counts), else in a new one behind the section's others.
    pub fn set(&mut self, section: &str, key: &str, value: &str) {
        let all = self.sections(section);
        let of = |i: &usize| matches!(line(&self.lines[*i]), Line::Key(k) if k.eq_ignore_ascii_case(key));
        if let Some(i) = all.iter().flat_map(|&(from, to)| from..to).rfind(of) {
            let (head, old) = self.lines[i].split_once('=').expect("a key's line");
            let start = old.len() - old.trim_start_matches([' ', '\t']).len();
            let (space, old) = old.split_at(start);
            // (A colour begins with a `#`; behind anything else it is a comment.)
            let first = usize::from(old.starts_with('#'));
            let stop = old[first..].find(['#', ';', '\r', '\n']).map_or(old.len(), |n| n + first);
            let stop = old[..stop].trim_end().len();
            // (A colour ends at a blank: `#112233 the thread`.)
            let stop = if first == 1 { old[..stop].find([' ', '\t']).unwrap_or(stop) } else { stop };
            self.lines[i] = format!("{head}={space}{value}{}", &old[stop..]);
            return;
        }
        let at = match all.first() {
            Some(&s) => self.behind(s),
            None => {
                let at = self.lines.len();
                if at > 0 {
                    self.insert(at, String::new());
                }
                self.insert(self.lines.len(), format!("[{section}]"));
                self.lines.len()
            }
        };
        self.insert(at, format!("{key} = {value}"));
    }

    /// Takes the lines of `key` out of `[section]`.
    pub fn unset(&mut self, section: &str, key: &str) {
        for (from, to) in self.sections(section).into_iter().rev() {
            for i in (from..to).rev() {
                if matches!(line(&self.lines[i]), Line::Key(k) if k.eq_ignore_ascii_case(key)) {
                    self.lines.remove(i);
                }
            }
        }
    }

    /// Adds `[section]` with these lines behind the last section whose name
    /// starts as `like`, else at the end.
    pub fn add(&mut self, section: &str, like: &str, settings: &[(&str, String)]) {
        let mut last = None;
        for (i, l) in self.lines.iter().enumerate() {
            if let Line::Section(n) = line(l) {
                last = if n.to_lowercase().starts_with(like) { Some(i) } else { last };
            }
        }
        let mut at = match last {
            Some(from) => {
                let to = (from + 1..self.lines.len()).find(|&i| matches!(line(&self.lines[i]), Line::Section(_))).unwrap_or(self.lines.len());
                self.behind((from, to))
            }
            None => self.lines.len(),
        };
        let mut put = vec![String::new(), format!("[{section}]")];
        put.extend(settings.iter().map(|(k, v)| format!("{k} = {v}")));
        for text in put {
            self.insert(at, text);
            at += 1;
        }
    }

    /// Takes `[section]` out: its head and settings. Comments behind the last
    /// setting stay, they may be the next section's.
    pub fn remove(&mut self, section: &str) {
        for s in self.sections(section).into_iter().rev() {
            let mut to = self.behind(s);
            // (Its blank line goes with it.)
            if self.lines.get(to).is_some_and(|l| l.trim().is_empty()) {
                to += 1;
            }
            self.lines.drain(s.0..to);
        }
    }

    pub fn rename(&mut self, section: &str, new: &str) {
        for (at, _) in self.sections(section) {
            let l = &self.lines[at];
            let (from, to) = (l.find('[').unwrap_or(0), l.find(']').unwrap_or(l.len() - 1));
            self.lines[at] = format!("{}[{new}]{}", &l[..from], &l[to + 1..]);
        }
    }

    /// Writes the file: a new one beside it, the old one to `.bak`, then the
    /// new one in its place. So there is a whole file at every moment.
    pub fn write(&self, path: &Path) -> Result<(), String> {
        let bytes = self.bytes()?;
        let (new, old) = (path.with_extension("ini.new"), path.with_extension("ini.bak"));
        let said = |what: &'static str| move |e: std::io::Error| format!("{what}: {e}");
        {
            use std::io::Write;
            let mut f = std::fs::File::create(&new).map_err(said("LuciaNylon.ini.new"))?;
            f.write_all(&bytes).and_then(|()| f.sync_all()).map_err(said("LuciaNylon.ini.new"))?;
        }
        if path.exists() {
            std::fs::copy(path, &old).map_err(said("LuciaNylon.ini.bak"))?;
        }
        std::fs::rename(&new, path).map_err(|e| {
            let _ = std::fs::remove_file(&new);
            format!("LuciaNylon.ini: {e}")
        })
    }
}

/// Profiles by their exact name, as the reader has it; the rest as it comes.
/// (Names of before the first release are those of now.)
fn same(a: &str, b: &str) -> bool {
    let (a, b) = (&*crate::settings::section(a), &*crate::settings::section(b));
    if b.starts_with("profile.") { a == b } else { a.eq_ignore_ascii_case(b) }
}

#[cfg(test)]
mod tests {
    use super::*;

    const TEXT: &str = "; first\r\n[general]\r\nprofile_key = F11 ; the key\r\nunknown = 7\r\n\r\n; legs\r\n[combfix]\r\nprofile = satin\r\n\r\n; satin\r\n[profile.satin]\r\ncenter_cov=0,77\r\ncolor =  #3a1a00 ; brown\r\nodd_key = árvíztűrő\r\n; the next one's\r\n[profile.b]\r\nsheen = 1";

    #[test]
    fn a_change_leaves_all_else() {
        let mut ini = Ini::parse(TEXT.as_bytes());
        assert_eq!(ini.bytes().unwrap(), TEXT.as_bytes());
        ini.set("profile.satin", "center_cov", "0.5");
        ini.set("profile.satin", "color", "#aabbcc");
        ini.set("general", "profile_key", "F7");
        let want = TEXT.replace("0,77", "0.5").replace("#3a1a00", "#aabbcc").replace("F11 ;", "F7 ;");
        assert_eq!(ini.text(), want);
        // A key that is not there goes behind the section's last one.
        ini.set("combfix", "lace_color", "original");
        ini.set("profile.satin", "sheen", "0.9");
        ini.set("profile.b", "toe_cov", "1");
        let want = want
            .replace("= satin\r\n", "= satin\r\nlace_color = original\r\n")
            .replace("árvíztűrő\r\n", "árvíztűrő\r\nsheen = 0.9\r\n")
            + "\r\ntoe_cov = 1\r\n";
        assert_eq!(ini.text(), want);
        ini.set("fishnet", "profile", "b");
        assert_eq!(ini.text(), want + "\r\n[fishnet]\r\nprofile = b\r\n");
    }

    #[test]
    fn sections_come_and_go() {
        let mut ini = Ini::parse(TEXT.as_bytes());
        ini.add("profile.új", "profile.", &[("sheen", "0.2".into())]);
        assert_eq!(ini.text(), format!("{TEXT}\r\n\r\n[profile.új]\r\nsheen = 0.2\r\n"));
        ini.rename("profile.új", "profile.más");
        assert!(ini.text().ends_with("\r\n[profile.más]\r\nsheen = 0.2\r\n"));
        ini.remove("profile.más");
        assert_eq!(ini.text(), format!("{TEXT}\r\n\r\n"));
        ini.remove("profile.satin");
        assert!(ini.text().contains("; satin\r\n; the next one's\r\n[profile.b]"), "{}", ini.text());
    }

    #[test]
    fn the_encoding_stays() {
        let wide: Vec<u8> = [0xFF, 0xFE].into_iter().chain(TEXT.encode_utf16().flat_map(u16::to_le_bytes)).collect();
        let marked = [b"\xEF\xBB\xBF", TEXT.as_bytes()].concat();
        // (In Windows-1250: ű is FB, ő is F5.)
        let bytes: Vec<u8> = TEXT.chars().map(|c| match c { 'ű' => 0xFB, 'ő' => 0xF5, c => c as u8 }).collect();
        for own in [wide, marked, bytes.clone()] {
            let mut ini = Ini::parse(&own);
            assert_eq!(ini.bytes().unwrap(), own);
            ini.set("profile.satin", "center_cov", "0,77");
            assert_eq!(ini.bytes().unwrap(), own);
        }
        let mut ini = Ini::parse(&bytes);
        ini.set("combfix", "profile", "ő");
        assert!(ini.bytes().is_err());
    }

    #[test]
    fn a_file_is_replaced_whole_and_the_last_one_kept() {
        let dir = std::env::temp_dir().join(format!("lucia-nylon-ini-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("LuciaNylon.ini");
        std::fs::write(&path, TEXT).unwrap();
        let mut ini = Ini::read(&path).unwrap();
        ini.set("combfix", "profile", "b");
        ini.write(&path).unwrap();
        assert_eq!(std::fs::read_to_string(dir.join("LuciaNylon.ini.bak")).unwrap(), TEXT);
        assert_eq!(std::fs::read_to_string(&path).unwrap(), ini.text());
        assert_eq!(std::fs::read_dir(&dir).unwrap().count(), 2);
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
