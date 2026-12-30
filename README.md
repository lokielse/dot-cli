<div align="center">

# dot

**How much code is in here? Type `dot`.**

A fast, modern **code counter for your terminal**: lines of code, comments and blanks for
every language, a donut of the whole project, and the files behind each number.
It counted 28 million lines in 0.8 seconds.

[![CI](https://github.com/lokielse/dot-cli/actions/workflows/ci.yml/badge.svg)](https://github.com/lokielse/dot-cli/actions/workflows/ci.yml)
![Rust 1.88+](https://img.shields.io/badge/Rust-1.88%2B-black?logo=rust)
![macOS and Linux](https://img.shields.io/badge/macOS%20%7C%20Linux-black)
[![License: MIT](https://img.shields.io/badge/license-MIT-blue)](LICENSE)

[Install](#install) · [Usage](#usage) · [JSON](#json-and-files) · [What is counted](#what-is-counted) · [Speed](#speed)

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="docs/images/languages-dark.png">
  <img src="docs/images/languages-light.png" width="860" alt="dot in a terminal: totals for code, files, lines, comments and blanks, a donut chart by language and a sortable table of eleven languages">
</picture>

</div>

## Why dot?

You open an unfamiliar project and want to know what you are dealing with: two thousand lines or
two hundred thousand, mostly Rust or mostly generated JSON? GitHub's sidebar shows percentages but
no line counts, and only for code you have pushed.

- **One short command.** `dot` in any directory, on code that never leaves your machine.
- **An answer you can explore.** Sort by any column, then press Enter to see which files make up a language.
- **Your code, not your dependencies.** `.git`, `node_modules`, `target` and whatever `.gitignore` lists are left out without any setup.
- **Ready for scripts.** Plain text in a pipe, JSON with one flag.

## Features

- 🍩 **Donut and totals** at a glance, in GitHub's language colours
- ⚡ **Live numbers** while a large tree is still being scanned
- ↕️ **Sort by any column** with the arrow keys or a click on its header
- 📂 **Files of a language**, largest first
- 🌗 **Dark and light terminals**, true colour or 256 colours
- 📐 **Fits any window**: a narrow one hides the donut first, then the less important columns
- 🧾 **JSON or plain text**, to standard output or a file

<div align="center">
<img src="docs/images/files.png" width="860" alt="The Rust files of a project, sorted by lines of code, with the third one selected">
</div>

## Install

Requires **Rust 1.88** or newer.

```sh
cargo install --git https://github.com/lokielse/dot-cli
```

> **Graphviz also has a command named `dot`.** If you have both, the one whose directory comes
> first in your `PATH` runs; `which -a dot` lists them.

## Usage

```sh
dot                  # the current directory
dot /some/path       # another directory, or a single file
dot --all            # include everything that is normally left out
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

### JSON and files

```sh
dot --json                          # JSON on standard output
dot --json | jq .total.code         # just the number of lines of code
dot -o report.json                  # JSON in a file, chosen by its name
dot -o report.txt                   # the same table as text
dot | head                          # plain text in a pipe
```

```json
{
  "total": { "files": 213, "lines": 47943, "code": 38897, "comments": 4557, "blanks": 4489 },
  "languages": [
    { "name": "Rust", "percent": 91.52, "files": 165, "lines": 43024, "code": 35600, "comments": 3490, "blanks": 3934 }
  ],
  "unreadable": 0
}
```

Shortened to one language and fewer line breaks. `unreadable` is the number of files and
directories that could not be read. An existing output file is replaced, and never counted.

## What is counted

Tests and documentation are counted. `dot` leaves out:

- files matched by `.gitignore`, `.ignore` and Git's own exclude files, also outside a Git repository
- hidden files and directories, such as `.git` and `.local`
- directories named `node_modules`, `bower_components`, `jspm_packages`, `vendor`, `target`, `dist`,
  `build`, `out`, `obj`, `__pycache__`, `venv`, `site-packages`, `Pods`, `Carthage`, `DerivedData`
  or `coverage`

The path you name is always scanned, even if it is on this list or ignored: `dot target` works.
`--all` turns all of these rules off.

Lines are classified by [tokei](https://github.com/XAMPPRocky/tokei). Code embedded in another
language, such as a code block in a Markdown file, counts toward the file that contains it, so the
lines of a language always add up to the lines of its files.

## Speed

Files are walked and counted on all CPU cores, and excluded directories are never opened.

| 58,343 files, 28 million lines | Time |
|---|---:|
| `dot --all` | **787 ms** |
| `tokei --hidden --no-ignore` 15.0.0 | 910 ms |

Median of 10 runs on an Apple M5 Pro with 18 cores, with the files already in the disk cache. Both
report the same counts for every language.

## Is dot right for you?

| ✅ Good fit if you… | ❌ Look elsewhere if you need… |
|---|---|
| Want a quick feel for the size of a project | Counts for a GitHub repository without cloning it ([OctoCounts](https://github.com/huanglizhuo/OctoCounts)) |
| Like to explore the result, not just read it | Changes over time or between commits |
| Need simple totals by language in a script | Every file in the output, or YAML and CBOR ([tokei](https://github.com/XAMPPRocky/tokei)) |

## Credits

Inspired by [OctoCounts](https://github.com/huanglizhuo/OctoCounts). Counting is done by
[tokei](https://github.com/XAMPPRocky/tokei), the interface is built with
[Ratatui](https://github.com/ratatui/ratatui), and language colours come from
[github-linguist](https://github.com/github-linguist/linguist).

## License

[MIT](LICENSE)
