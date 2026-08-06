# rarity-ranker

*Elo-based trait-rarity engine, built during my employment at Treasure (Mar – Aug 2022).*
An implicit way of defining rarities for each trait in an NFT collection. Written in Rust so most OS's can run the binaries, making it very accessible and fast.

The executable in https://github.com/TheBigMort/rarity-ranker/blob/main/rarity-ranker/rarity-ranker can be used in MacOS. To use it, create a folder and download the executable into the folder and create 2 folders, "config" and "in". All of your traits into the "in" folder. The program categorizes your traits based on the folder they are located in. For example, put your "head" traits into a folder named "head"(placed in the "in" folder).

If you have issues with the binary or dont feel like using it you can clone this repo, run "cargo b --release" (assuming you have rustup installed) and continue with the steps above.

## Ranking a text file (no folders)

If you just want to rank a flat list of items rather than image traits in folders, pass a line-separated text file as an argument:

```
rarity-ranker items.txt
```

- One item per line. Blank lines and duplicate items are ignored.
- You're shown pairs and pick the rarer one, just like folder mode. Pick "Save and exit" any time to stop.
- Progress is cached next to the input file (`items.cache.json`), so re-running continues where you left off — no `config` folder is needed in this mode.
- Results (rarest first) are written next to the input file as `items.ranked.txt` (one item per line) and `items.ranked.json` (`rank`, `title`, `elo`).

Running with no argument keeps the original folder-based behavior described above.
