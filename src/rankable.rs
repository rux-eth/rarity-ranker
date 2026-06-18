mod rating_algo;
pub mod setup;
use dialoguer::{theme::ColorfulTheme, Select};
use serde::Serialize;
use serde_json::to_writer_pretty;
use std::error::Error;
use std::{
    collections::{HashMap, HashSet},
    fs, path,
};

use walkdir::{DirEntry, WalkDir};

#[derive(Debug, Serialize)]
pub struct Category {
    traits: Vec<Trait>,
    pub dir_path: path::PathBuf,
    // Text-file mode: traits come from lines, not files, so the loop skips the
    // rename/JSON menu and output goes through `write_rankings` instead.
    #[serde(skip)]
    text_mode: bool,
}
#[derive(Debug, Eq, Ord, PartialEq, PartialOrd, Serialize)]
struct Trait {
    title: String,
    path: path::PathBuf,
    elo: i64,
}
impl Category {
    pub fn new(dp: path::PathBuf) -> Self {
        match get_traits(&dp) {
            Ok(t) => Category {
                traits: t,
                dir_path: dp,
                text_mode: false,
            },
            Err(err) => panic!("{}", err),
        }
    }
    // Build a category from a line-separated text file: one item per non-empty
    // line, blanks and duplicates ignored. The item text becomes the title.
    pub fn from_items_file(path: &path::PathBuf) -> Result<Self, Box<dyn Error>> {
        let content = fs::read_to_string(path)?;
        Ok(Category {
            traits: parse_items(&content, path),
            dir_path: path.clone(),
            text_mode: true,
        })
    }
    // Write the ranked items (rarest first) next to the input file, as both a
    // plain `<stem>.ranked.txt` (one item per line) and a `<stem>.ranked.json`.
    pub fn write_rankings(&mut self, items_path: &path::PathBuf) -> Result<(), Box<dyn Error>> {
        #[derive(Serialize)]
        struct Ranked<'a> {
            rank: usize,
            title: &'a str,
            elo: i64,
        }
        self.traits.sort_by(|a, b| b.elo.cmp(&a.elo));
        let txt_path = setup::sibling(items_path, "ranked.txt");
        let body: String = self
            .traits
            .iter()
            .map(|t| t.title.clone())
            .collect::<Vec<String>>()
            .join("\n");
        fs::write(&txt_path, format!("{}\n", body))?;
        let json_path = setup::sibling(items_path, "ranked.json");
        let ranked: Vec<Ranked> = self
            .traits
            .iter()
            .enumerate()
            .map(|(i, t)| Ranked {
                rank: i + 1,
                title: &t.title,
                elo: t.elo,
            })
            .collect();
        to_writer_pretty(&fs::File::create(&json_path)?, &ranked)?;
        println!(
            "Wrote rankings (rarest first) to:\n  {}\n  {}",
            txt_path.display(),
            json_path.display()
        );
        Ok(())
    }
    pub fn best_matchup(&self) -> (usize, usize) {
        let mut best: (usize, usize) = (0, 0);
        let mut l: f64 = 1.01f64;
        let length: usize = self.traits.len();
        for n in 0..length {
            for x in (n + 1)..length {
                let s = self.spread(&(n, x));
                /*                 println!(
                    "\n{}\n{}\n{:#?}",
                    self.traits[n].title, self.traits[x].title, s
                ); */
                if s.2 < l {
                    l = s.2;
                    best = (n, x);
                }
            }
        }
        if best.0 == best.1 {
            panic!("Indices match");
        }
        (best.0, best.1)
    }
    pub fn spread(&self, indices: &(usize, usize)) -> (f64, f64, f64) {
        let p: (f64, f64) =
            rating_algo::predict_outcome((self.traits[indices.0].elo, self.traits[indices.1].elo));
        (p.0, p.1, (p.0 - p.1).abs())
    }
    pub fn assign_rarities(&mut self, make_json: bool) -> Result<(), Box<dyn Error>> {
        fn rename_file(path: &path::PathBuf, rank: usize) {
            let path_str: &str = path.to_str().unwrap();
            let mut pieces: Vec<String> = path_str.split(".").map(|s| String::from(s)).collect();
            let sec_2_last = pieces.len() - 2;
            let prev_name = &pieces[sec_2_last];
            if !prev_name.ends_with(format!("_{}", rank).as_str()) {
                pieces[sec_2_last] = format!("{}_{}", prev_name, rank);
                let new = &pieces.join(".");
                println!("prev: {}\nnew: {}", path_str, new);
                fs::rename(path_str, new).expect("Could not rank file");
            }
        }
        self.traits.sort_by(|a, b| b.elo.cmp(&a.elo));
        if make_json {
            let mut cursor: path::PathBuf = (&self.dir_path).to_path_buf();
            cursor.push("rankings.json");
            to_writer_pretty(&fs::File::create(&cursor)?, &self)?;
        } else {
            for (rank, t) in (&self.traits).iter().enumerate() {
                let mut cursor = (&self.dir_path).to_path_buf();
                cursor.push(&t.title);
                if !cursor.is_file() {
                    panic!("File not found: {}", &t.title);
                }
                rename_file(&cursor, rank + 1);
            }
        }
        Ok(())
    }
    pub fn rank(&mut self, config: &mut setup::Config) {
        if self.traits.len() < 2 {
            println!("Need at least 2 items to rank.");
            return;
        }
        loop {
            let best: (usize, usize) = self.best_matchup();
            let p: (f64, f64, f64) = self.spread(&best);

            let a_wins: bool;
            if p.2 > config.settings.precision {
                if self.text_mode {
                    println!("All items have been ranked.");
                } else {
                    println!("All Traits Have Been Rated. Rename files or make JSON?");
                    match match Select::with_theme(&ColorfulTheme::default())
                        .item("Rename Files")
                        .item("Make JSON")
                        .item("Do Nothing")
                        .default(2)
                        .interact()
                        .expect("Could not read input")
                    {
                        0 => self.assign_rarities(false),
                        1 => self.assign_rarities(true),
                        2 => Ok(()),
                        _ => panic!("Invalid input"),
                    } {
                        Ok(_) => println!("Successfully ranked traits"),
                        Err(e) => panic!("{}", e),
                    }
                }
                break;
            }
            if let Some(map) = config.history.get(&self.traits[best.0].title) {
                if let Some(winner) = map.get(&self.traits[best.1].title) {
                    if winner == &self.traits[best.0].title {
                        a_wins = true;
                    } else {
                        a_wins = false;
                    }
                } else {
                    println!("Pick the more rare one:");
                    let choice = Select::with_theme(&ColorfulTheme::default())
                        .item(&self.traits[best.0].title)
                        .item(&self.traits[best.1].title)
                        .item("Save and exit")
                        .default(2)
                        .interact()
                        .expect("Could not read input");
                    match choice {
                        0 => {
                            a_wins = true;
                        }
                        1 => {
                            a_wins = false;
                        }
                        2 => {
                            break;
                        }
                        _ => {
                            panic!("Invalid input");
                        }
                    }
                }
            } else if let Some(map) = config.history.get(&self.traits[best.1].title) {
                if let Some(winner) = map.get(&self.traits[best.0].title) {
                    if winner == &self.traits[best.0].title {
                        a_wins = true;
                    } else {
                        a_wins = false;
                    }
                } else {
                    println!("Pick the more rare one:");
                    let choice = Select::with_theme(&ColorfulTheme::default())
                        .item(&self.traits[best.0].title)
                        .item(&self.traits[best.1].title)
                        .item("Save and exit")
                        .default(2)
                        .interact()
                        .expect("Could not read input");
                    match choice {
                        0 => {
                            a_wins = true;
                        }
                        1 => {
                            a_wins = false;
                        }
                        2 => {
                            break;
                        }
                        _ => {
                            panic!("Invalid input");
                        }
                    }
                }
            } else {
                println!("Pick the more rare one:");
                let choice = Select::with_theme(&ColorfulTheme::default())
                    .item(&self.traits[best.0].title)
                    .item(&self.traits[best.1].title)
                    .item("Save and exit")
                    .default(2)
                    .interact()
                    .expect("Could not read input");
                match choice {
                    0 => {
                        a_wins = true;
                    }
                    1 => {
                        a_wins = false;
                    }
                    2 => {
                        break;
                    }
                    _ => {
                        panic!("Invalid input");
                    }
                }
            }

            if a_wins {
                self.traits[best.0].elo =
                    rating_algo::update_rating(&self.traits[best.0].elo, &1f64, &p.0);
                self.traits[best.1].elo =
                    rating_algo::update_rating(&self.traits[best.1].elo, &0f64, &p.1);
                config
                    .history
                    .entry((&self.traits[best.0].title).to_string())
                    .or_insert(HashMap::new())
                    .insert(
                        (&self.traits[best.1].title).to_string(),
                        (&self.traits[best.0].title).to_string(),
                    );
            } else {
                self.traits[best.0].elo =
                    rating_algo::update_rating(&self.traits[best.0].elo, &0f64, &p.0);
                self.traits[best.1].elo =
                    rating_algo::update_rating(&self.traits[best.1].elo, &1f64, &p.1);
                config
                    .history
                    .entry((&self.traits[best.0].title).to_string())
                    .or_insert(HashMap::new())
                    .insert(
                        (&self.traits[best.1].title).to_string(),
                        (&self.traits[best.1].title).to_string(),
                    );
            }
            setup::save_progress(&config).expect("Couldnt save progress");
        }
    }
}
fn parse_items(content: &str, source: &path::PathBuf) -> Vec<Trait> {
    let mut seen: HashSet<String> = HashSet::new();
    let mut traits: Vec<Trait> = Vec::new();
    for line in content.lines() {
        let title = line.trim();
        if title.is_empty() {
            continue;
        }
        if seen.insert(title.to_string()) {
            traits.push(Trait {
                title: title.to_string(),
                path: source.clone(),
                elo: 400,
            });
        }
    }
    traits
}
fn get_traits(path: &path::PathBuf) -> Result<Vec<Trait>, Box<dyn Error>> {
    if fs::metadata(path)?.is_dir() {
        let mut t: Vec<Trait> = Vec::new();

        for p in fs::read_dir(path)?.map(|elem| elem.unwrap().path()) {
            let file_name: &str = p.file_name().unwrap().to_str().unwrap();
            if file_name
                .split(".")
                .filter(|&elem| elem.len() > 0)
                .collect::<Vec<&str>>()
                .len()
                > 1
                && !&file_name.to_lowercase().ends_with("json")
            {
                t.push(Trait {
                    title: String::from(file_name),
                    path: p,
                    elo: 400,
                })
            }
        }
        Ok(t)
    } else {
        panic!("Path is not a directory: {:#?}", path)
    }
}
pub fn get_cats_deep(path: &path::PathBuf) -> Result<Vec<Category>, Box<dyn Error>> {
    fn is_hidden(entry: &DirEntry) -> bool {
        entry
            .file_name()
            .to_str()
            .map(|s| s.starts_with("."))
            .unwrap_or(false)
    }
    let mut dirs: Vec<path::PathBuf> = Vec::new();
    let walker = WalkDir::new(path).into_iter();
    for entry in walker.filter_entry(|e| !is_hidden(e)) {
        let file: path::PathBuf = entry?.into_path();
        if file.is_file() {
            match file.parent() {
                Some(parent) => {
                    let p: path::PathBuf = parent.to_path_buf();
                    if !dirs.contains(&p) {
                        dirs.push(p)
                    }
                }
                None => {}
            }
        }
    }
    let cats: Vec<Category> = dirs.iter().map(|c| Category::new(c.clone())).collect();
    Ok(cats)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parse_items_trims_dedupes_and_skips_blanks() {
        let src = path::PathBuf::from("items.txt");
        let items = parse_items("a\n\n  b \nb\na\n", &src);
        let titles: Vec<&str> = items.iter().map(|t| t.title.as_str()).collect();
        assert_eq!(titles, vec!["a", "b"]);
        assert!(items.iter().all(|t| t.elo == 400));
    }

    #[test]
    fn write_rankings_outputs_rarest_first() {
        // Higher elo = rarer (after the rating-update fix), so it lands at rank 1.
        let items_path = std::env::temp_dir().join("rr_test_items.txt");
        let mut cat = Category {
            traits: vec![
                Trait { title: "common".into(), path: items_path.clone(), elo: 300 },
                Trait { title: "rare".into(), path: items_path.clone(), elo: 500 },
                Trait { title: "mid".into(), path: items_path.clone(), elo: 400 },
            ],
            dir_path: items_path.clone(),
            text_mode: true,
        };
        cat.write_rankings(&items_path).unwrap();
        let txt = fs::read_to_string(setup::sibling(&items_path, "ranked.txt")).unwrap();
        assert_eq!(txt, "rare\nmid\ncommon\n");
    }
}
