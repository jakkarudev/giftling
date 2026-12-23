//! check_archive <folder>: imports a folder of gifts and Pokémon into a throwaway library and says what became of it.
use event_core::{mon::Mon, pokebox::PokemonBox, GameCode, Library};

fn main() -> Result<(), String> {
    let folder = std::env::args().nth(1).ok_or("usage: check_archive <folder>")?;
    let temporary = std::env::temp_dir().join(format!("check-archive-{}", std::process::id()));
    let mut library = Library::open(temporary.join("gifts"))?;
    let report = library.import(&[folder.clone().into()])?;
    println!("{} different gifts, {} repeats, {} refused", report.added, report.already_there, report.refused.len());
    for (name, why) in &report.refused {
        println!("  {name}: {why}");
    }
    for code in ["ADAE", "CPUE", "IPKE", "CPUJ", "CPUK", "IRBO", "IRAO", "IREO", "IRDO", "IRBJ", "IRDK", "IRAF"] {
        let code = GameCode::parse(code).unwrap();
        let count = library.all().filter(|g| g.suits(code)).count();
        println!("{} ({}): {count}", code.game.name(), code.language());
    }
    println!("language unknown: {}", library.all().filter(|g| g.languages.is_empty()).count());

    let mut pokemon = PokemonBox::open(temporary.join("box"))?;
    let report = pokemon.import(&[folder.into()])?;
    println!("{} different Pokémon, {} repeats, {} refused", report.added, report.already_there, report.refused.len());
    for (name, why) in &report.refused {
        println!("  {name}: {why}");
    }
    let intact = |b: &&event_core::pokebox::Boxed| {
        let mon = pokemon.get(&b.id).unwrap();
        Mon::from_wire(mon.generation, &mon.to_wire()).as_ref() == Ok(mon)
    };
    let all = pokemon.list();
    println!("{} of them survive a trade unchanged", all.iter().filter(intact).count());
    println!("{} have a name that can't be read", all.iter().filter(|b| b.pokemon.nickname.is_none()).count());
    let reopened = PokemonBox::open(temporary.join("box"))?.list().len();
    println!("{reopened} are still there after opening the box again");
    std::fs::remove_dir_all(temporary).map_err(|e| e.to_string())
}
