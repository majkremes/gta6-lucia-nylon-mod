//! The lace patterns in `LuciaNylon\lace`: `<name>.dds`, 512x512 A8, of which
//! the band (x >= 369) counts, and `<name>.height.dds`, 512x512 R16: its relief.

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::time::{Instant, SystemTime};

use crate::nylon::band::Pattern;
use crate::settings::is_original;

/// Those the DLL came with, in the order of the menu.
const SHIPPED: [&str; 10] =
    ["Dense lace", "Rose", "Baroque", "Leopard", "Gothic", "Butterfly", "Floral", "Vine", "Geometric", "Plain satin"];
/// What the name of a relief ends in.
const HEIGHT: &str = ".height";

/// When a pattern's files were written.
type Stamp = [Option<SystemTime>; 2];

/// What is wrong with a pattern's file.
struct Bad {
    why: String,
    /// It was said that the game's own lace shows.
    said: bool,
}

pub struct Laces {
    dir: PathBuf,
    names: Vec<String>,
    listed: Option<Instant>,
    /// By name: when the files were written, and what is in them.
    read: HashMap<String, (Stamp, Result<Pattern, Bad>)>,
}

impl Laces {
    pub fn new(dir: &Path) -> Laces {
        Laces { dir: dir.join("lace"), names: Vec::new(), listed: None, read: HashMap::new() }
    }

    /// The names of the patterns there are, ours first; looked for every two seconds at most.
    pub fn names(&mut self) -> &[String] {
        if self.listed.is_none_or(|t| t.elapsed().as_secs() >= 2) {
            self.listed = Some(Instant::now());
            let files = std::fs::read_dir(&self.dir).into_iter().flatten().flatten().map(|e| e.path());
            self.names = files
                .filter(|p| p.extension().is_some_and(|e| e.eq_ignore_ascii_case("dds")))
                .filter_map(|p| Some(p.file_stem()?.to_str()?.to_string()))
                .filter(|n| !n.to_lowercase().ends_with(HEIGHT))
                // (Names the ini can hold.)
                .filter(|n| !n.contains(['#', ';']) && n.trim() == n && !is_original(n))
                .collect();
            self.names.sort_by_key(|n| (SHIPPED.iter().position(|s| s.eq_ignore_ascii_case(n)).unwrap_or(SHIPPED.len()), n.to_lowercase()));
        }
        &self.names
    }

    /// The pattern `name`; none for the game's own, also where the file is
    /// missing or not a pattern (which is said once).
    pub fn pattern(&mut self, name: &str) -> Option<Pattern> {
        if is_original(name) {
            return None;
        }
        match self.look(name) {
            Ok(pattern) => Some(pattern.clone()),
            Err(bad) => {
                if !std::mem::replace(&mut bad.said, true) {
                    crate::say!("WARN  lace {name}: {}: the game's own lace shows", bad.why);
                }
                None
            }
        }
    }

    /// Why there is no pattern `name`, if so.
    pub fn missing(&mut self, name: &str) -> Option<String> {
        if is_original(name) {
            return None;
        }
        self.look(name).as_ref().err().map(|bad| bad.why.clone())
    }

    /// The pattern's files, read again only when they are others than before.
    fn look(&mut self, name: &str) -> &mut Result<Pattern, Bad> {
        let [path, height] = ["", HEIGHT].map(|end| self.dir.join(format!("{name}{end}.dds")));
        let stamp = [&path, &height].map(|p| std::fs::metadata(p).and_then(|m| m.modified()).ok());
        if self.read.get(name).is_some_and(|(seen, _)| *seen == stamp) {
            return &mut self.read.get_mut(name).expect("just seen").1;
        }
        let read = || {
            if name.contains(['/', '\\', ':']) {
                return Err("not the name of a file".into());
            }
            let flat = Pattern::parse(&std::fs::read(&path).map_err(|e| e.to_string())?)?;
            // (Satin by its name: a file cannot say how it shines.)
            let flat = if name.to_lowercase().contains("satin") { flat.smooth() } else { flat };
            let raised = std::fs::read(&height).map_err(|e| e.to_string()).and_then(|h| flat.clone().raised(&h));
            Ok::<_, String>(raised.unwrap_or_else(|e| {
                crate::say!("WARN  lace {name}: {name}{HEIGHT}.dds: {e}: the lace is flat");
                flat
            }))
        };
        let read = read().map_err(|why| Bad { why, said: false });
        &mut self.read.entry(name.to_string()).insert_entry((stamp, read)).into_mut().1
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::nylon::band::tests::{alpha_file, height_file};

    #[test]
    fn patterns_are_found_and_read() {
        let dir = std::env::temp_dir().join(format!("lucia-nylon-lace-{}", std::process::id()));
        let lace = dir.join("lace");
        std::fs::create_dir_all(&lace).unwrap();
        let mut laces = Laces::new(&dir);
        assert!(laces.names().is_empty());
        let (alpha, height) = (alpha_file(|_, _| 200), height_file(|x, _| (x % 8) as f32 / 8.0));
        for name in ["virág", "plain satin", "Geometric", "Vine", "Floral", "Broken", "Aster", "Cut", "Butterfly", "Dense lace", "Rose"] {
            std::fs::write(lace.join(format!("{name}.dds")), &alpha).unwrap();
        }
        for name in ["Floral.height", "plain satin.height", "Lonely.HEIGHT"] {
            std::fs::write(lace.join(format!("{name}.dds")), &height).unwrap();
        }
        std::fs::write(lace.join("bad.DDS"), b"no").unwrap();
        // An A8 file in place of a relief, and half of one.
        std::fs::write(lace.join("Broken.height.dds"), &alpha).unwrap();
        std::fs::write(lace.join("Cut.height.dds"), &height[..height.len() / 2]).unwrap();
        let mut laces = Laces::new(&dir);
        assert_eq!(laces.names(), ["Dense lace", "Rose", "Butterfly", "Floral", "Vine", "Geometric", "plain satin", "Aster", "bad", "Broken", "Cut", "virág"]);
        let mut of = |name: &str| laces.pattern(name).unwrap();
        let p = of("virág");
        assert!(p.levels.len() == 8 && p.levels.iter().flatten().all(|t| *t == 200));
        let (floral, satin) = (of("Floral"), of("plain satin"));
        assert_eq!(floral.heights.as_ref().unwrap().len(), 8);
        assert!(!floral.satin && satin.satin && floral != satin && floral != p);
        // Missing or bad: flat, and the pattern itself counts.
        for name in ["virág", "Vine", "Broken", "Cut"] {
            assert!(of(name).heights.is_none() && of(name) == p, "{name}");
        }
        // A relief put beside it later counts too.
        std::fs::write(lace.join("Vine.height.dds"), &height).unwrap();
        assert!(of("Vine") == floral);
        assert!(laces.pattern("bad").is_none() && laces.pattern("original").is_none() && laces.pattern("..\\x").is_none());
        assert!(laces.missing("bad").is_some() && laces.missing("Gone").is_some() && laces.missing("Vine").or(laces.missing("original")).is_none());
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
