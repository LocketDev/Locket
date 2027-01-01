//! The icons of the last windows as they were drawn, in one file: opening a hundred small ones and unpacking them took
//! a tenth of all it costs to open the window, and they came up a moment after the rest.

use rune::Pixels;
use std::collections::HashMap;
use std::path::Path;

/// Changes when the file does.
const START: &[u8] = b"locket icons 1\n";
/// About 300 icons. What wasn't on screen this time goes first.
const MOST: usize = 3 << 20;

/// An icon by the name of its file, which has no patch in it, and how many pixels wide it's drawn, 0 being the size it comes in.
pub type Key = (String, u32);

#[derive(Default)]
pub struct Shelf(HashMap<Key, Pixels>);

impl Shelf {
    pub fn load(file: &Path) -> Shelf { std::fs::read(file).ok().and_then(Shelf::read).unwrap_or_default() }

    /// `None` for a file that isn't whole.
    fn read(all: Vec<u8>) -> Option<Shelf> {
        let (mut i, mut icons) = (START.len(), HashMap::new());
        if !all.starts_with(START) { return None }
        while i < all.len() {
            let n = |k: usize| Some(u16::from_le_bytes(all.get(i + 2 * k..i + 2 * k + 2)?.try_into().ok()?) as usize);
            let (name, px, w, h) = (n(0)?, n(1)?, n(2)?, n(3)?);
            let path = std::str::from_utf8(all.get(i + 8..i + 8 + name)?).ok()?;
            let start = i + 8 + name;
            i = start + w * h * 4;
            if i > all.len() { return None }
            icons.insert((path.into(), px as u32), Pixels::from_rgba(w as u32, h as u32, all[start..i].to_vec()));
        }
        Some(Shelf(icons))
    }

    pub fn get(&self, key: &Key) -> Option<Pixels> { self.0.get(key).cloned() }

    /// Keeps the ones used this time, and as many of the others as there's room for. When they're all here already there's nothing to do.
    pub fn save(&self, file: &Path, used: &HashMap<Key, Pixels>) {
        if used.keys().all(|k| self.0.contains_key(k)) { return }
        let mut out = Vec::with_capacity(MOST.min(START.len() + (used.len() + self.0.len()) * 10_000));
        out.extend_from_slice(START);
        let mut put = |key: &Key, w: u32, h: u32, p: &[u8]| {
            if out.len() + p.len() + key.0.len() + 8 > MOST || w > 512 || h > 512 { return }
            for n in [key.0.len() as u32, key.1, w, h] { out.extend((n as u16).to_le_bytes()) }
            out.extend(key.0.as_bytes());
            out.extend(p);
        };
        for (key, p) in used.iter().chain(self.0.iter().filter(|i| !used.contains_key(i.0))) { p.with_rgba(|w, h, p| put(key, w, h, p)); }
        let _ = crate::cache::write(file, out);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn icons_come_back_as_they_were_and_a_damaged_file_is_left() {
        let d = crate::cache::tests::home("shelf");
        let file = d.join("icons.bin");
        let icon = |v: u8, z: u32| Pixels::from_rgba(z, z, vec![v; (z * z * 4) as usize]);
        Shelf::load(&file).save(&file, &HashMap::from([(("a".into(), 20), icon(1, 20)), (("a".into(), 0), icon(2, 64))]));
        let s = Shelf::load(&file);
        let first = |s: &Shelf, key: &str, px: u32| s.get(&(key.into(), px)).and_then(|p| p.with_rgba(|w, h, p| (w, h, p[0], p.len())));
        assert_eq!(first(&s, "a", 0), Some((64, 64, 2, 64 * 64 * 4)));
        assert!(s.get(&("a".into(), 21)).is_none());
        s.save(&file, &HashMap::from([(("b".into(), 20), icon(3, 20))]));
        let s = Shelf::load(&file);
        assert_eq!((s.0.len(), first(&s, "a", 20).unwrap().2, first(&s, "b", 20).unwrap().2), (3, 1, 3), "the others stay");
        let all = std::fs::read(&file).unwrap();
        for n in [0, 5, START.len() + 1, START.len() + 9, all.len() / 2, all.len() - 1] { assert!(Shelf::read(all[..n].to_vec()).is_none(), "{n}") }
        // More than there's room for: this window's are the ones that stay.
        s.save(&file, &(0..14).map(|n| ((format!("c{n}"), 256), icon(4, 256))).collect());
        let now = Shelf::load(&file);
        assert!(std::fs::metadata(&file).unwrap().len() <= MOST as u64 && now.0.keys().filter(|k| k.0.starts_with('c')).count() >= 11);
        let _ = std::fs::remove_dir_all(file.parent().unwrap());
    }
}
