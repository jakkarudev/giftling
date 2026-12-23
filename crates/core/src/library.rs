//! The user's gift files, kept in a folder: `<id>.myg` (Gen 4) or `<id>.wc5full` (Gen 5) each, plus `library.json` for what the files don't say.
use crate::game::{Game, GameCode, Generation};
use crate::gift::Gift;
use serde::{Deserialize, Serialize};
use sha1::{Digest, Sha1};
use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::{Path, PathBuf};

#[derive(Clone, Debug)]
pub struct Shelved {
    pub id: String,
    pub gift: Gift,
    /// The file name it was imported from.
    pub source: String,
    /// Languages it was made for, learnt from folder names such as `CPUE`. Empty when unknown.
    pub languages: BTreeSet<char>,
}

impl Shelved {
    /// Files don't say their language, so a gift from an unnamed folder might suit any.
    pub fn suits(&self, code: GameCode) -> bool {
        self.gift.fits(code) && (self.languages.is_empty() || self.languages.contains(&code.gift_language()))
    }
}

#[derive(Default, Serialize, Deserialize)]
struct Note {
    source: String,
    languages: BTreeSet<char>,
}

#[derive(Default, Debug, Serialize)]
pub struct ImportReport {
    pub added: usize,
    pub already_there: usize,
    /// Gift files that couldn't be used: name and reason.
    pub refused: Vec<(String, String)>,
}

pub struct Library {
    folder: PathBuf,
    gifts: BTreeMap<String, Shelved>,
}

const MAX_DEPTH: usize = 8;

impl Library {
    pub fn open(folder: impl Into<PathBuf>) -> Result<Library, String> {
        let folder = folder.into();
        fs::create_dir_all(&folder).map_err(|e| format!("Can't create the gift folder: {e}"))?;
        let notes: BTreeMap<String, Note> = fs::read(folder.join("library.json"))
            .ok()
            .and_then(|b| serde_json::from_slice(&b).ok())
            .unwrap_or_default();
        let mut library = Library { folder, gifts: BTreeMap::new() };
        for entry in fs::read_dir(&library.folder).map_err(|e| format!("Can't read the gift folder: {e}"))?.flatten() {
            let path = entry.path();
            if !is_gift_file(&path) {
                continue;
            }
            // A file someone damaged by hand is left alone, just not shown.
            let Some(gift) = fs::read(&path).ok().and_then(|b| Gift::parse(&b).ok()) else { continue };
            let id = id_of(&gift);
            let note = notes.get(&id);
            library.gifts.insert(
                id.clone(),
                Shelved {
                    source: note.map_or_else(|| gift.file_name(), |n| n.source.clone()),
                    languages: note.map(|n| n.languages.clone()).unwrap_or_default(),
                    id,
                    gift,
                },
            );
        }
        Ok(library)
    }

    pub fn all(&self) -> impl Iterator<Item = &Shelved> {
        self.gifts.values()
    }

    pub fn get(&self, id: &str) -> Option<&Shelved> {
        self.gifts.get(id)
    }

    /// Files, or folders with everything inside them. Files of other kinds are passed over in folders.
    pub fn import(&mut self, paths: &[PathBuf]) -> Result<ImportReport, String> {
        let mut report = ImportReport::default();
        for path in paths {
            if path.is_dir() {
                self.import_folder(path, 0, &mut report)?;
            } else {
                self.import_file(path, &mut report)?;
            }
        }
        self.save()?;
        Ok(report)
    }

    fn import_folder(&mut self, folder: &Path, depth: usize, report: &mut ImportReport) -> Result<(), String> {
        let Ok(entries) = fs::read_dir(folder) else {
            report.refused.push((name_of(folder), "This folder can't be opened.".into()));
            return Ok(());
        };
        for entry in entries.flatten() {
            // Links are skipped: they can lead round in circles.
            match entry.file_type() {
                Ok(t) if t.is_dir() && depth < MAX_DEPTH => self.import_folder(&entry.path(), depth + 1, report)?,
                Ok(t) if t.is_file() && is_gift_file(&entry.path()) => {
                    // `.bin` can be anything; only complete Gen 5 gifts have this size.
                    let other = has_extension(&entry.path(), &["bin"]) && entry.metadata().map_or(true, |m| m.len() != 720);
                    if !other {
                        self.import_file(&entry.path(), report)?;
                    }
                }
                _ => {}
            }
        }
        Ok(())
    }

    fn import_file(&mut self, path: &Path, report: &mut ImportReport) -> Result<(), String> {
        let source = name_of(path);
        let size = fs::metadata(path).map(|m| m.len());
        let gift = match &size {
            Ok(n) if *n > 4096 => Err("This isn't a gift file (.myg, .pcd, .pgf or .wc5full): it's too big.".to_string()),
            Ok(_) => fs::read(path).map_err(|e| format!("This file can't be read: {e}")).and_then(|b| Gift::parse(&b)),
            Err(e) => Err(format!("This file can't be read: {e}")),
        };
        let bare = size.as_ref().is_ok_and(|n| *n == 204);
        let mut gift = match gift {
            Ok(gift) => gift,
            Err(why) => {
                report.refused.push((source, why));
                return Ok(());
            }
        };
        if bare {
            gift.only_for(&games_in_name(&source));
        }
        let language = language_in_name(&source).or_else(|| language_from_folders(path));
        let id = id_of(&gift);
        let save = |gift: &Gift| {
            fs::write(self.folder.join(format!("{id}.{}", gift.extension())), gift.file()).map_err(|e| format!("Can't save the gift: {e}"))
        };
        if !self.gifts.contains_key(&id) {
            save(&gift)?;
            report.added += 1;
            self.gifts.insert(id.clone(), Shelved { id: id.clone(), gift, source, languages: BTreeSet::new() });
        } else {
            report.already_there += 1;
            let known = self.gifts.get_mut(&id).unwrap();
            // A complete Gen 5 file knows more than the bare card did.
            if gift.generation == Generation::Five && !bare && known.gift.file() != gift.file() {
                save(&gift)?;
                known.gift = gift;
            }
        }
        if let (Some(language), Some(shelved)) = (language, self.gifts.get_mut(&id)) {
            shelved.languages.insert(language);
        }
        Ok(())
    }

    fn save(&self) -> Result<(), String> {
        let notes: BTreeMap<_, _> =
            self.gifts.values().map(|s| (&s.id, Note { source: s.source.clone(), languages: s.languages.clone() })).collect();
        let text = serde_json::to_vec_pretty(&notes).map_err(|e| e.to_string())?;
        // Written beside, then swapped in, so a crash can't leave half a file.
        let temporary = self.folder.join("library.json.new");
        fs::write(&temporary, text)
            .and_then(|_| fs::rename(&temporary, self.folder.join("library.json")))
            .map_err(|e| format!("Can't save the gift library: {e}"))
    }
}

fn id_of(gift: &Gift) -> String {
    Sha1::digest(gift.essence()).iter().map(|b| format!("{b:02x}")).collect()
}

fn name_of(path: &Path) -> String {
    path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default()
}

/// Archives sort gifts by game code (`CPUE`) or by language (`ENG`); the folder closest to the file counts.
fn language_from_folders(path: &Path) -> Option<char> {
    path.ancestors().skip(1).map(name_of).find_map(|folder| match folder.as_str() {
        "ENG" => Some('E'),
        "FRE" => Some('F'),
        "GER" => Some('D'),
        "ITA" => Some('I'),
        "SPA" => Some('S'),
        "JPN" => Some('J'),
        "KOR" => Some('K'),
        // All western Gen 5 gifts share the folder of the English game, so that one says nothing.
        "IRAO" | "IRBO" | "IRDO" | "IREO" => None,
        other => GameCode::parse(other).map(GameCode::gift_language),
    })
}

/// The event gallery ends its names with it, `Ray Metagross (ENG).pgf`, Gen 5 downloads say it at
/// either end: `G0032_victini_en.bin`, `GER_032.bin`.
fn language_in_name(name: &str) -> Option<char> {
    let name = name.rsplit_once('.').map_or(name, |(stem, _)| stem);
    let all = [("ENG", "en", 'E'), ("FRE", "fr", 'F'), ("GER", "de", 'D'), ("ITA", "it", 'I'), ("SPA", "es", 'S'), ("JPN", "ja", 'J'), ("KOR", "ko", 'K')];
    let (first, last) = (name.split('_').next().unwrap_or_default(), name.rsplit('_').next().unwrap_or_default());
    if first == "SPN" {
        return Some('S');
    }
    let says = |long: &str, short: &str| name.contains(&format!("({long})")) || first == long || last == short;
    all.into_iter().find(|(long, short, _)| says(long, short)).map(|(.., letter)| letter)
}

/// The event gallery starts its names with the games: `0132 BWB2W2 - Ray Metagross (ENG).pgf`.
fn games_in_name(name: &str) -> Vec<Game> {
    let games = name.split(' ').nth(1).filter(|_| name.contains(" - ")).unwrap_or_default();
    let all = [("B2", Game::Black2), ("W2", Game::White2), ("B", Game::Black), ("W", Game::White)];
    let (mut rest, mut found) = (games, Vec::new());
    while let Some((letters, game)) = all.iter().find(|(l, _)| rest.starts_with(l)) {
        rest = &rest[letters.len()..];
        found.push(*game);
    }
    if rest.is_empty() { found } else { Vec::new() }
}

fn has_extension(path: &Path, all: &[&str]) -> bool {
    path.extension().is_some_and(|e| all.iter().any(|x| e.eq_ignore_ascii_case(x)))
}

fn is_gift_file(path: &Path) -> bool {
    has_extension(path, &["myg", "pcd", "pgf", "wc5", "wc5full", "bin"])
}

#[cfg(test)]
mod tests {
    use super::*;

    fn card(fill: u8, games: u16) -> Vec<u8> {
        let mut card = vec![fill; 856];
        card[0x14C..0x14E].copy_from_slice(&games.to_le_bytes());
        card
    }

    #[test]
    fn learns_the_language_from_folder_names() {
        for (path, language) in [
            ("x/CPUF/a.myg", Some('F')),
            ("x/Wondercards/KOR/a.pcd", Some('K')),
            ("x/ENG/Battle Revolution Items/a.pcd", Some('E')),
            ("x/other/a.pcd", None),
            ("x/IRAO/a.bin", None),
            ("x/IRAJ/a.bin", Some('J')),
        ] {
            assert_eq!(language_from_folders(Path::new(path)), language, "{path}");
        }
        assert_eq!(language_in_name("0132 BWB2W2 - Ray Metagross (SPA).pgf"), Some('S'));
        assert_eq!(language_in_name("G0032_victini_de.bin"), Some('D'));
        assert_eq!((language_in_name("SPN_033-B.bin"), language_in_name("ITA_002.bin")), (Some('S'), Some('I')));
        assert_eq!(language_in_name("16dp.myg"), None);
        assert_eq!(games_in_name("0132 BWB2W2 - Ray Metagross (SPA).pgf").len(), 4);
        assert_eq!(games_in_name("0132 B2 - Something (SPA).pgf"), [Game::Black2]);
        assert_eq!(games_in_name("0132 XY - Something (SPA).pgf"), []);
        assert_eq!(games_in_name("Big W thing.pgf"), []);
    }

    #[test]
    fn imports_a_folder_and_remembers_it() {
        let (from, to) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
        for (path, data) in [
            ("CPUE/a.pcd", card(1, 0x1000)),
            ("CPUF/a.pcd", card(1, 0x1000)),
            ("ADAE/b.pcd", card(2, 0x0C00)),
            ("somewhere/c.PCD", card(3, 0x0180)),
            ("RMCE/kart.bin", vec![0; 99]),
            ("CPUE/broken.myg", vec![0; 99]),
        ] {
            let path = from.path().join(path);
            fs::create_dir_all(path.parent().unwrap()).unwrap();
            fs::write(path, data).unwrap();
        }
        let mut library = Library::open(to.path()).unwrap();
        let report = library.import(&[from.path().to_path_buf()]).unwrap();
        assert_eq!((report.added, report.already_there, report.refused.len()), (3, 1, 1), "{report:?}");

        let again = Library::open(to.path()).unwrap();
        let suits = |l: &Library, code: &str| l.all().filter(|s| s.suits(GameCode::parse(code).unwrap())).count();
        assert_eq!((suits(&again, "CPUE"), suits(&again, "CPUF"), suits(&again, "CPUD")), (1, 1, 0));
        assert_eq!((suits(&again, "APAE"), suits(&again, "APAP"), suits(&again, "APAF")), (1, 1, 0), "Pearl shares Diamond's folder");
        assert_eq!(suits(&again, "IPKJ"), 1, "a gift of unknown language is offered to all");

    }
}
