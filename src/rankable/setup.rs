use dialoguer::{theme::ColorfulTheme, Select};
use serde::{Deserialize, Serialize};
use serde_json::{from_reader, to_writer_pretty};
use std::io::Write;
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
                eprintln!(
                    "Warning: progress cache {:?} is corrupt and could not be read.",
                    cursor
                );
                let backup = cursor.with_extension("corrupt");
                match fs::rename(cursor, &backup) {
                    Ok(_) => eprintln!(
                        "Backed up the corrupt file to {:?}. Starting fresh.",
                        backup
                    ),
                    Err(_) => eprintln!("Could not back up the corrupt file. Starting fresh."),
                }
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
// Atomically replace `path` with `bytes`: write a sibling temp file, fsync it,
// then rename it over the destination. POSIX rename is atomic, so an interrupted
// write (Ctrl-C, kill, panic) can never leave the destination truncated — a
// reader always sees either the complete old file or the complete new one.
pub fn write_atomic(path: &path::Path, bytes: &[u8]) -> Result<(), Box<dyn Error>> {
    let tmp = path.with_extension("tmp");
    let mut file = fs::File::create(&tmp)?;
    file.write_all(bytes)?;
    file.sync_all()?;
    fs::rename(&tmp, path)?;
    Ok(())
}
// Same guarantee for JSON values. Streams into the temp file; if serialization
// fails partway, the temp file is left partial but the destination is untouched.
pub fn write_json_atomic<T: Serialize>(path: &path::Path, value: &T) -> Result<(), Box<dyn Error>> {
    let tmp = path.with_extension("tmp");
    let file = fs::File::create(&tmp)?;
    let mut writer = io::BufWriter::new(file);
    to_writer_pretty(&mut writer, value)?;
    let file = writer.into_inner().map_err(|e| e.into_error())?;
    file.sync_all()?;
    fs::rename(&tmp, path)?;
    Ok(())
}
pub fn save_progress(config: &Config) -> Result<(), Box<dyn Error>> {
    // Text-file mode: persist only the match history, beside the input file.
    if let Some(cache) = &config.cache_path {
        write_json_atomic(cache, &config.history)?;
        return Ok(());
    }
    let mut cursor: path::PathBuf = config_dir();
    cursor.push("settings.json");
    write_json_atomic(&cursor, &config.settings)?;
    cursor.pop();
    cursor.push("cache.json");
    write_json_atomic(&cursor, &config.history)?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    // A value that streams one entry, then errors — reproduces the reported
    // "truncated, unterminated JSON" symptom in the temp file.
    struct PartialThenFail;
    impl Serialize for PartialThenFail {
        fn serialize<S: serde::Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
            use serde::ser::SerializeMap;
            let mut m = s.serialize_map(Some(2))?;
            m.serialize_entry("written", &true)?;
            Err(serde::ser::Error::custom("interrupted mid-write"))
        }
    }

    fn read_map(path: &path::Path) -> HashMap<String, String> {
        from_reader(io::BufReader::new(fs::File::open(path).unwrap())).unwrap()
    }

    #[test]
    fn atomic_write_round_trips_and_leaves_no_tmp() {
        let dest = env::temp_dir().join("rr_atomic_ok.json");
        let _ = fs::remove_file(&dest);
        let data: HashMap<String, String> = HashMap::from([("x".to_string(), "y".to_string())]);
        write_json_atomic(&dest, &data).unwrap();
        assert_eq!(read_map(&dest), data);
        assert!(
            !dest.with_extension("tmp").is_file(),
            "temp file should be renamed away on success"
        );
        let _ = fs::remove_file(&dest);
    }

    #[test]
    fn atomic_write_preserves_old_file_on_partial_write() {
        let dest = env::temp_dir().join("rr_atomic_fail.json");
        let good: HashMap<String, String> = HashMap::from([("k".to_string(), "v".to_string())]);
        write_json_atomic(&dest, &good).unwrap();
        // A save interrupted mid-write must NOT clobber the existing good file.
        assert!(write_json_atomic(&dest, &PartialThenFail).is_err());
        assert_eq!(read_map(&dest).get("k").map(String::as_str), Some("v"));
        let _ = fs::remove_file(&dest);
        let _ = fs::remove_file(dest.with_extension("tmp"));
    }

    #[test]
    fn corrupt_cache_is_backed_up_and_starts_fresh() {
        let cache = env::temp_dir().join("rr_corrupt_cache.json");
        let backup = cache.with_extension("corrupt");
        let _ = fs::remove_file(&backup);
        fs::write(&cache, b"{ \"a\": ").unwrap(); // truncated / unparseable
        let history = load_history(&cache);
        assert!(history.is_empty());
        assert!(backup.is_file(), "corrupt cache should be backed up");
        assert!(!cache.is_file(), "corrupt cache should be moved aside");
        let _ = fs::remove_file(&backup);
    }
}
