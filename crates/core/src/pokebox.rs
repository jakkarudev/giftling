//! The player's Pokémon outside their games, kept in a folder: one `.pk4` or `.pk5` file each, plus `box.json`.
use crate::game::Generation;
use crate::mon::{Mon, MonView};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};

/// Writes a file so that a crash leaves either the old one or the new one, never half of it.
pub(crate) fn write_safely(path: &Path, data: &[u8]) -> Result<(), String> {
    let new = path.with_extension("new");
    fs::File::create(&new)
        .and_then(|mut f| f.write_all(data).and_then(|()| f.sync_all()))
        .and_then(|()| fs::rename(&new, path))
        .map_err(|e| format!("Can't save {}: {e}", path.display()))
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Kept {
    /// The game it came from, or the file.
    pub from: String,
    /// When it arrived, in seconds since 1970.
    pub at: i64,
    /// False once it went (back) to a game. What stays behind is a copy, in case something goes wrong.
    pub here: bool,
}

#[derive(Clone, Debug, Serialize)]
pub struct Boxed {
    pub id: String,
    pub pokemon: MonView,
    #[serde(flatten)]
    pub kept: Kept,
}

/// Without a folder, everything is forgotten at the end: for tests and the practice DS.
#[derive(Default)]
pub struct PokemonBox {
    folder: Option<PathBuf>,
    all: HashMap<String, (Mon, Kept)>,
}

impl PokemonBox {
    pub fn open(folder: impl Into<PathBuf>) -> Result<PokemonBox, String> {
        let folder = folder.into();
        fs::create_dir_all(&folder).map_err(|e| format!("Can't create {}: {e}", folder.display()))?;
        let mut notes: HashMap<String, Kept> =
            fs::read(folder.join("box.json")).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default();
        let mut all = HashMap::new();
        for entry in fs::read_dir(&folder).map_err(|e| e.to_string())?.flatten() {
            let Some(mon) = generation_of(&entry.path()).and_then(|g| Mon::from_file(g, &fs::read(entry.path()).ok()?).ok()) else {
                continue;
            };
            let at = entry.metadata().and_then(|m| m.modified()).map(|t| chrono::DateTime::<chrono::Utc>::from(t).timestamp());
            let id = mon.id();
            let kept = notes.remove(&id).unwrap_or(Kept { from: String::new(), at: at.unwrap_or(0), here: true });
            all.insert(id, (mon, kept));
        }
        Ok(PokemonBox { folder: Some(folder), all })
    }

    fn save_notes(&self) -> Result<(), String> {
        let Some(folder) = &self.folder else { return Ok(()) };
        let notes: HashMap<_, _> = self.all.iter().map(|(id, (_, kept))| (id, kept)).collect();
        write_safely(&folder.join("box.json"), &serde_json::to_vec_pretty(&notes).unwrap())
    }

    /// Saves it before returning.
    pub fn put(&mut self, mon: Mon, from: &str) -> Result<String, String> {
        let id = mon.id();
        if let Some(folder) = &self.folder {
            write_safely(&folder.join(format!("{id}.{}", mon.extension())), mon.to_file())?;
        }
        self.all.insert(id.clone(), (mon, Kept { from: from.into(), at: chrono::Utc::now().timestamp(), here: true }));
        self.save_notes()?;
        Ok(id)
    }

    pub fn get(&self, id: &str) -> Option<&Mon> {
        self.all.get(id).map(|(mon, _)| mon)
    }

    pub fn is_here(&self, id: &str) -> bool {
        self.all.get(id).is_some_and(|(_, kept)| kept.here)
    }

    pub fn set_here(&mut self, id: &str, here: bool) -> Result<(), String> {
        if let Some((_, kept)) = self.all.get_mut(id) {
            kept.here = here;
        }
        self.save_notes()
    }

    pub fn remove(&mut self, id: &str) -> Result<(), String> {
        let Some((mon, _)) = self.all.get(id) else { return Ok(()) };
        if let Some(folder) = &self.folder {
            fs::remove_file(folder.join(format!("{id}.{}", mon.extension()))).map_err(|e| format!("Can't delete it: {e}"))?;
        }
        self.all.remove(id);
        self.save_notes()
    }

    /// Newest first.
    pub fn list(&self) -> Vec<Boxed> {
        let mut all: Vec<_> = self
            .all
            .iter()
            .map(|(id, (mon, kept))| Boxed { id: id.clone(), pokemon: mon.view(), kept: kept.clone() })
            .collect();
        all.sort_by(|a, b| (b.kept.at, a.pokemon.species, &a.id).cmp(&(a.kept.at, b.pokemon.species, &b.id)));
        all
    }

    /// Files, or folders with everything inside them. Files of other kinds are passed over in folders.
    pub fn import(&mut self, paths: &[PathBuf]) -> Result<crate::library::ImportReport, String> {
        let mut report = crate::library::ImportReport::default();
        let mut waiting: Vec<(PathBuf, bool)> = paths.iter().rev().map(|p| (p.clone(), true)).collect();
        while let Some((path, chosen)) = waiting.pop() {
            if path.is_dir() {
                let mut inside: Vec<_> = fs::read_dir(&path).into_iter().flatten().flatten().collect();
                inside.sort_by_key(|e| std::cmp::Reverse(e.file_name()));
                // Links aren't followed, so nothing can go round in circles.
                inside.retain(|e| e.file_type().is_ok_and(|t| !t.is_symlink()));
                waiting.extend(inside.into_iter().map(|e| (e.path(), false)));
                continue;
            }
            let name = path.file_name().unwrap_or_default().to_string_lossy().into_owned();
            let mut problem = |why: String| report.refused.push((name.clone(), why));
            let Some(generation) = generation_of(&path) else {
                if chosen {
                    problem("This isn't a Pokémon file (.pk4 or .pk5).".into());
                }
                continue;
            };
            let data = match fs::metadata(&path) {
                Ok(m) if m.len() > 4096 => Err("This isn't a Pokémon file (.pk4 or .pk5): it's too big.".to_string()),
                Ok(_) => fs::read(&path).map_err(|e| format!("Can't read the file: {e}")),
                Err(e) => Err(format!("Can't read the file: {e}")),
            };
            match data.and_then(|d| Mon::from_file(generation, &d)) {
                Ok(mon) if self.all.contains_key(&mon.id()) => report.already_there += 1,
                Ok(mon) => {
                    if let Some(folder) = &self.folder {
                        write_safely(&folder.join(format!("{}.{}", mon.id(), mon.extension())), mon.to_file())?;
                    }
                    let kept = Kept { from: name, at: chrono::Utc::now().timestamp(), here: true };
                    self.all.insert(mon.id(), (mon, kept));
                    report.added += 1;
                }
                Err(why) => problem(why),
            }
        }
        self.save_notes()?;
        Ok(report)
    }
}

fn generation_of(path: &Path) -> Option<Generation> {
    match path.extension()?.to_str()?.to_ascii_lowercase().as_str() {
        "pk4" => Some(Generation::Four),
        "pk5" => Some(Generation::Five),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::mon::tests::mon;

    #[test]
    fn remembers_everyone() {
        let folder = tempfile::tempdir().unwrap();
        let at = folder.path().join("box");
        let mut all = PokemonBox::open(&at).unwrap();
        let haunter = all.put(mon(Generation::Four, 93, 1, 0), "Platinum").unwrap();
        let lampent = all.put(mon(Generation::Five, 608, 2, 0), "Black").unwrap();
        all.set_here(&haunter, false).unwrap();

        let mut again = PokemonBox::open(&at).unwrap();
        assert_eq!(again.list().len(), 2);
        assert!(!again.is_here(&haunter) && again.is_here(&lampent));
        assert_eq!(again.get(&haunter), all.get(&haunter));
        again.remove(&lampent).unwrap();
        assert_eq!(PokemonBox::open(&at).unwrap().list().len(), 1);
    }

    #[test]
    fn imports_files_and_folders() {
        let folder = tempfile::tempdir().unwrap();
        let files = folder.path().join("files");
        fs::create_dir_all(files.join("deep")).unwrap();
        fs::write(files.join("deep/a.PK4"), mon(Generation::Four, 25, 1, 0).to_file()).unwrap();
        fs::write(files.join("b.pk5"), &mon(Generation::Five, 25, 1, 0).to_file()[..136]).unwrap();
        fs::write(files.join("c.pk4"), [0; 136]).unwrap();
        fs::write(files.join("notes.txt"), "hello").unwrap();
        let mut all = PokemonBox::open(folder.path().join("box")).unwrap();
        let report = all.import(std::slice::from_ref(&files)).unwrap();
        assert_eq!((report.added, report.already_there, report.refused.len()), (2, 0, 1), "{:?}", report.refused);
        assert_eq!(all.import(std::slice::from_ref(&files)).unwrap().already_there, 2);
        assert_eq!(all.import(&[files.join("notes.txt")]).unwrap().refused.len(), 1);
        assert_eq!(PokemonBox::open(folder.path().join("box")).unwrap().list().len(), 2);
    }
}
