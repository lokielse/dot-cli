# dot

Type `dot` in any directory to see how much code is in it, and in which
languages.

```
  dot  ~/dot-cli                                                                    17 files · 5ms

  2,480              17                 2,898              149                269
  code               files              lines              comments           blanks

        ▄▄▄██████▄▄▄              Language                     %  ▾code   files   lines   comments
      ▄██████████████▄        ▌ ● Rust                     98.9%  2,453      14   2,792         93
    ▄█████▀▀▀▀▀▀▀▀█████▄        ● TOML                      1.1%     27       1      32          0
   █████▀          ▀█████       ● Markdown                    0%      0       2      74         56
  ▄████              ████▄
  █████    2,480     █████
  █████     code     █████
  ▀████              ████▀
   █████▄          ▄█████
    ▀█████▄▄▄▄▄▄▄▄█████▀
      ▀██████████████▀
        ▀▀▀██████▀▀▀

  ↑↓ move   ←→ sort column   r reverse   ⏎ files   q quit
```

The real thing is in colour, updates while it scans, and adapts to the size of
the terminal.

## Install

With Rust 1.88 or later, from a clone of this repository:

```sh
cargo install --path .
```

Graphviz also installs a command named `dot`. If you have both, the one whose
directory comes first in your `PATH` runs; `which -a dot` lists them.

## Use

```sh
dot               # the current directory
dot /some/path    # another directory, or a single file
dot --all         # include everything that is normally left out
dot | cat         # plain text instead of the interactive view
```

| Key | Action |
|---|---|
| `↑` `↓`, `k` `j`, mouse wheel | Move |
| `PgUp` `PgDn`, `g` `G`, `Home` `End` | Move by a page, or to the first or last row |
| `←` `→`, click on a header | Choose the column to sort by |
| `r`, second click on a header | Reverse the order |
| `Enter` | List the files of the selected language |
| `Esc`, `Backspace` | Back to the languages |
| `q`, `Ctrl-C` | Quit |

## What is counted

`dot` leaves out:

- files matched by `.gitignore`, `.ignore` and Git's own exclude files, also
  outside a Git repository
- hidden files and directories, such as `.git` and `.local`
- directories named `node_modules`, `bower_components`, `jspm_packages`,
  `vendor`, `target`, `dist`, `build`, `out`, `obj`, `__pycache__`, `venv`,
  `site-packages`, `Pods`, `Carthage`, `DerivedData` or `coverage`

Tests and documentation are counted. The path you name is always scanned, even
if it is on this list. `--all` turns all of these rules off.

Lines are classified by [tokei](https://github.com/XAMPPRocky/tokei). Code
embedded in another language, such as a code block in a Markdown file, counts
toward the file that contains it, so the lines of a language always add up to
the lines of its files.

## Speed

Files are walked and counted on all CPU cores, and excluded directories are
never opened. Median of 10 runs on an Apple M5 Pro with 18 cores, files already
in the disk cache, counting everything in a tree of 58,343 files and 28 million
lines:

| Command | Time |
|---|---:|
| `dot --all` | 787 ms |
| `tokei --hidden --no-ignore` 15.0.0 | 910 ms |

## Credits

Inspired by [OctoCounts](https://github.com/huanglizhuo/OctoCounts). Counting
is done by [tokei](https://github.com/XAMPPRocky/tokei), and language colours
come from [github-linguist](https://github.com/github-linguist/linguist).
