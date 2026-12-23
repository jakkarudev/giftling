//! Sprites the user downloaded, one small file each. The app itself contains none: they are Nintendo's artwork.

use base64::{engine::general_purpose::STANDARD, Engine};
use std::collections::BTreeMap;
use std::fs;
use std::path::Path;

const BIGGEST: usize = 64 * 1024;
const PNG: &[u8] = b"\x89PNG\r\n\x1a\n";

/// `pokemon/shiny/350` is kept as `pokemon+shiny+350.png`. Any other sort of name is refused.
fn file_name(name: &str) -> Option<String> {
    let fine = |c: char| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-' || c == '/';
    (!name.is_empty() && name.len() < 100 && name.chars().all(fine)).then(|| format!("{}.png", name.replace('/', "+")))
}

pub fn save(folder: &Path, name: &str, image: &[u8]) -> Result<(), String> {
    let file = file_name(name).ok_or("That isn't a picture name.")?;
    if !image.starts_with(PNG) || image.len() > BIGGEST {
        return Err(format!("The picture \u{201c}{name}\u{201d} arrived damaged."));
    }
    fs::create_dir_all(folder).and_then(|_| fs::write(folder.join(file), image)).map_err(|e| format!("Can't save a picture: {e}"))
}

/// Every picture as an address an `<img>` can show.
pub fn all(folder: &Path) -> BTreeMap<String, String> {
    let entries = fs::read_dir(folder).into_iter().flatten().flatten();
    entries
        .filter_map(|entry| {
            let name = entry.file_name().to_str()?.strip_suffix(".png")?.replace('+', "/");
            let image = fs::read(entry.path()).ok().filter(|i| i.starts_with(PNG))?;
            Some((name, format!("data:image/png;base64,{}", STANDARD.encode(image))))
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keeps_pictures_inside_their_folder() {
        for bad in ["", "../settings", "c:/x", "a\\b", "A", "x.png", "a+b"] {
            assert_eq!(file_name(bad), None, "{bad}");
        }
        let folder = std::env::temp_dir().join(format!("giftling-pictures-{}", std::process::id()));
        assert!(all(&folder).is_empty());
        let image = [PNG, b"rest"].concat();
        save(&folder, "pokemon/shiny/350", &image).unwrap();
        assert!(save(&folder, "items/x", b"<html>").is_err());
        let found = all(&folder);
        fs::remove_dir_all(&folder).unwrap();
        assert_eq!(found.keys().collect::<Vec<_>>(), ["pokemon/shiny/350"]);
        assert!(found["pokemon/shiny/350"].starts_with("data:image/png;base64,iVBORw0KGgpyZXN0"));
    }
}
