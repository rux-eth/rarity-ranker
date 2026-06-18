use dialoguer::{theme::ColorfulTheme, Select};
use serde::{Deserialize, Serialize};
use serde_json::{from_reader, to_writer_pretty};
use std::{collections::HashMap, env, error::Error, fs, io, path};

#[derive(Debug, Deserialize, Serialize)]
pub struct Config {
    pub history: HashMap<String, HashMap<String, String>>,
    pub settings: Settings,
    // When set (text-file mode), progress is saved here instead of the
    // exe-relative `config/` folder. Not part of the on-disk format.
    #[serde(skip)]
    pub cache_path: Option<path::PathBuf>,
}
#[derive(Debug, Deserialize, Serialize)]
pub struct Settings {
    pub precision: f64,
    pub trait_path: path::PathBuf,
}

pub fn get_config() -> Config {
    let c = Config {
        history: get_history(),
        settings: get_settings(),
        cache_path: None,
    };
    save_progress(&c).expect("Could not save progress");
    c
}
// Build a self-contained config for ranking a single line-separated text file.
// Progress is cached next to the input file, so no `config/` folder is needed.
pub fn get_config_for_file(items_path: &path::PathBuf) -> Config {
    let cache_path = sibling(items_path, "cache.json");
    Config {
        history: load_history(&cache_path),
        settings: Settings {
            precision: 0.98,
            trait_path: items_path.clone(),
        },
        cache_path: Some(cache_path),
    }
}
// Build a path next to `base` reusing its file stem, e.g.
// `items.txt` + "ranked.txt" -> `items.ranked.txt` in the same directory.
pub fn sibling(base: &path::PathBuf, suffix: &str) -> path::PathBuf {
    let stem = base
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or("rankings");
    let mut p = match base.parent() {
        Some(parent) => parent.to_path_buf(),
        None => path::PathBuf::new(),
    };
    p.push(format!("{}.{}", stem, suffix));
    p
}
fn get_history() -> HashMap<String, HashMap<String, String>> {
    let mut cursor: path::PathBuf = config_dir();
    cursor.push("cache.json");
    load_history(&cursor)
}
fn load_history(cursor: &path::PathBuf) -> HashMap<String, HashMap<String, String>> {
    if cursor.is_file() {
        let file = fs::File::open(cursor).expect("Error reading settings");
        let reader = io::BufReader::new(file);
        match from_reader(reader) {
            Ok(res) => {
                println!("Saved progress file found. Would you like to continue progress?");
                let choice = Select::with_theme(&ColorfulTheme::default())
                    .item("Continue progress")
                    .item("Start over")
                    .default(0)
                    .interact()
                    .expect("Could not read input");
                match choice {
                    0 => res,
                    _ => {
                        println!("Are you sure you want to start over? All previous progress will be lost and overwritten");
                        let choice = Select::with_theme(&ColorfulTheme::default())
                            .item("Do not start over")
                            .item("Start over")
                            .default(0)
                            .interact()
                            .expect("Could not read input");
                        match choice {
                            0 => load_history(cursor),
                            _ => HashMap::new(),
                        }
                    }
                }
            }
            Err(_) => {
                println!("No saved progress found. Starting new progress");
                HashMap::new()
            }
        }
    } else {
        println!("No saved progress found. Starting new progress");

        HashMap::new()
    }
}
fn get_settings() -> Settings {
    fn new_settings() -> Settings {
        let mut cursor: path::PathBuf = config_dir();
        cursor.pop();
        cursor.push("in");
        Settings {
            precision: 0.98,
            trait_path: cursor,
        }
    }
    let mut cursor: path::PathBuf = config_dir();
    cursor.push("settings.json");
    if cursor.is_file() {
        let file = fs::File::open(&cursor).expect("Error reading settings");
        let reader = io::BufReader::new(file);
        match from_reader(reader) {
            Ok(res) => {
                println!("Saved settings file found. Use previous settings?");
                let choice = Select::with_theme(&ColorfulTheme::default())
                    .item("Use saved settings")
                    .item("Make new settings")
                    .default(0)
                    .interact()
                    .expect("Could not read input");
                if choice == 0 {
                    res
                } else {
                    new_settings()
                }
            }
            Err(_) => {
                println!("No saved settings file found.");
                new_settings()
            }
        }
    } else {
        println!("No saved settings file found.");

        new_settings()
    }
}

fn config_dir() -> path::PathBuf {
    let mut cursor: path::PathBuf;
    if let Ok(dir) = env::current_exe() {
        cursor = match dir.parent() {
            Some(p) => p.to_path_buf(),
            None => panic!("Invalid location for executable. Please read README for details."),
        };
        cursor.push("config");
        if !cursor.is_dir() {
            panic!("No config directory found. Please read README");
        }
        return cursor;
    } else {
        panic!("Could not determine exe directory")
    }
}
pub fn save_progress(config: &Config) -> Result<(), Box<dyn Error>> {
    // Text-file mode: persist only the match history, beside the input file.
    if let Some(cache) = &config.cache_path {
        to_writer_pretty(&fs::File::create(cache)?, &config.history)?;
        return Ok(());
    }
    let mut cursor: path::PathBuf = config_dir();
    cursor.push("settings.json");
    to_writer_pretty(&fs::File::create(&cursor)?, &config.settings)?;
    cursor.pop();
    cursor.push("cache.json");
    to_writer_pretty(&fs::File::create(&cursor)?, &config.history)?;
    Ok(())
}
