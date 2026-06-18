mod rankable;
use std::error::Error;
use std::{env, path};

fn main() -> Result<(), Box<dyn Error>> {
    // `rarity-ranker <items.txt>` ranks a line-separated text file of items
    // (no folders/categories). With no argument, run the folder-based mode.
    let args: Vec<String> = env::args().collect();
    if args.len() > 1 {
        return rank_items_file(&path::PathBuf::from(&args[1]));
    }

    let mut config: rankable::setup::Config = rankable::setup::get_config();
    let cats: Vec<rankable::Category> = rankable::get_cats_deep(&config.settings.trait_path)?;
    let mut counter = 0;
    let length = cats.len();
    for mut c in cats {
        counter += 1;
        println!(
            "\n\nCurrently Ranking Category {} / {}\nPath: {:#?}\n\n",
            counter, length, &c.dir_path
        );
        c.rank(&mut config);
    }

    Ok(())
}

fn rank_items_file(items_path: &path::PathBuf) -> Result<(), Box<dyn Error>> {
    if !items_path.is_file() {
        panic!("Not a file: {:#?}", items_path);
    }
    let mut config = rankable::setup::get_config_for_file(items_path);
    let mut category = rankable::Category::from_items_file(items_path)?;
    println!("\n\nRanking items from: {:#?}\n\n", items_path);
    category.rank(&mut config);
    category.write_rankings(items_path)?;
    Ok(())
}
