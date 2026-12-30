# dot: design

Status: approved 2026-12-30.

## Intent

Type `dot` in any directory and see its size and language make-up in the
terminal, without pushing to GitHub or opening a web page. The reference is the
OctoCounts report: headline totals, a language donut and a sortable table.

## Goals

- `dot`, `dot .` and `dot /some/path`.
- Fast: parallel walk and count, and excluded directories are never entered.
- A polished, modern full-screen TUI that shows numbers growing during a scan.

## Non-goals

- Remote repositories, history, badges, config files.
- Our own language definitions or line-counting rules.

## Behaviour

- **Headline**: code, files, lines, comments, blanks; path, file count and
  elapsed time in the header.
- **Table**: Language, %, code, files, lines, comments, blanks. Percent is the
  share of total code. Default sort is code, descending, with an arrow on the
  active column.
- **Donut**: share of code by language, total in the centre.
- **Keys**: up/down (and j/k) move, left/right change sort column, `r` reverses,
  Enter lists the files of the selected language, Esc goes back, `q` or Ctrl-C
  quits. The mouse wheel scrolls; clicking a header sorts by it.
- **Colour**: GitHub language colours, legible on dark and light terminals.
- **Narrow terminals**: hide the donut first, then drop columns.
- **Not a TTY**: when stdout is piped, print a plain-text table and exit.
- **JSON and files** (added on request): `--json` prints JSON; `-o FILE` writes
  the report to a file, as JSON when the name ends in `.json` or with `--json`,
  otherwise as the plain-text table. Neither opens the TUI. The output file is
  never counted.
- **Errors**: a missing path prints a message to stderr and exits non-zero.
  Unreadable files are skipped and their number is shown. The terminal is always
  restored, including on panic.

## Counting scope

- Respect `.gitignore` and related ignore files.
- Skip all hidden files and directories (`.git`, `.local`, ...).
- Skip well-known dependency and build directories: `node_modules`, `target`,
  `dist`, `build`, `vendor`, `__pycache__` and similar.
- Tests and docs are counted.
- `--all` turns all of these exclusions off.
- The path the user names is always scanned, even if its own name is excluded.
  Ignore rules that would leave nothing of it are dropped. Inside a Git
  repository, rules from outside the repository do not apply.

## Approaches

1. **tokei as a library, own walker, ratatui (chosen).** Mature counting rules
   for hundreds of languages. Owning the walk gives live progress and prunes
   directories before entering them.
2. Own counting engine. Possibly faster, but we would maintain the rules for
   every language.
3. Run an installed `tokei` command. Little code, but an extra install for users
   and no live progress.

Interaction: full-screen (chosen) over print-and-exit, because sorting and
drilling into files need a live screen. The cost is that no result stays in the
scrollback.

## Constraints

- The command is named `dot`, as requested. Graphviz also installs a `dot`; the
  README must mention that PATH order decides which one runs.
- Repository content is in English.

## Left to the builder

Module layout, exact excluded-directory list, spacing, column drop order,
fallback colour for languages without a GitHub colour.
