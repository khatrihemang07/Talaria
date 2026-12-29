# statement-reader

Reads a bank, card or payment-app file (PDF, CSV, XLS, XLSX) into transactions. It is run once per file, and the two sides talk only through [CONTRACT.md](CONTRACT.md) (version 2). Why it is a Python program: [ADR 0015](../../docs/adr/0015-statements-are-read-by-a-python-program.md).

## Using it

Two commands. `<source>` is this folder, which may be read-only. `<environment>` is a folder outside it. Needs [uv](https://docs.astral.sh/uv/), and the internet the first time, when uv downloads the libraries and, if the Mac has none, Python 3.12. Setting up also compiles the libraries, since a read never writes bytecode.

Set up, once and again whenever `uv.lock` changes:

```
UV_PROJECT_ENVIRONMENT=<environment> uv sync --frozen --no-dev --project <source>
```

Read one file, with the request on standard input:

```
<environment>/bin/python -I -B <source>/run.py < request.json
```

`-I` keeps the user's Python settings and folders out. `-B` stops it writing into `<source>`: `-I` also ignores `PYTHONDONTWRITEBYTECODE`, so the flag is needed. Nothing is built or installed from `<source>`, so a new version of it is used at once.

## A file is untrusted

| Limit | Diagnostics code |
|---|---|
| File over 20 MB | `file_too_large` |
| PDF over 500 pages | `too_many_pages` |
| A sheet over 50,000 rows | `too_many_rows` |
| A sheet over 2,000,000 cells, merged and linked ranges counted, or a workbook over 5,000,000 XML elements | `too_many_cells` |
| Workbook that unpacks over 100 MB, or holds over 10,000 entries | `unzipped_too_large` |

Each ends with `outcome: unsupported`, stage `open` and exit 0.

- **Time:** the program limits itself to 60 seconds of processor time, after which the system ends it (`SIGXCPU`). The caller should also limit the time it waits.
- **Memory is not capped on macOS, only time.** The system refuses those limits. A crafted PDF with huge compressed streams can use a lot of memory until the time limit.
- **Network:** none. Making a socket raises an error.
- **Output:** standard output holds the result and standard error the log lines. Whatever a library prints or warns is dropped, and an unexpected error is logged by its type only, so neither holds a password or anything from the file.
- A decrypted copy can be read by its owner only.

## Drawn figures

Some bills draw their figures in fonts whose letters look like digits (`read/scrambled.py`). What is seen is read; invisible text underneath never is.

- A figure is decoded by the fonts of its own characters. A sign or currency mark before it, in any font, and a direction mark after it are kept.
- The key comes from the font family: a name without its subset tag and weight. The characters of all its fonts must fit one run of ten letters, else the family has no key and nothing is guessed.
- A word shaped like a figure that could not be decoded is marked unread when a currency mark is stuck to it, or its family could draw figures (capitals only, and one of its fonts fits a run). Capitals such as `REF.NO` in ordinary text have neither.
- A summary label whose own value is unread gets no value, rather than one from elsewhere.

## Layout

- `statement_reader/open/`: `sniff` (format from the first bytes) and `unlock` (passwords and their case variants).
- `statement_reader/read/`: `pdf_words` (the `PageReader` seam: words and ruling lines) and `sheet` (a `Grid`).
- `statement_reader/vocabulary.toml`: header synonyms, date formats, stop markers, issuer markers, and the `[installments]` words (the installment suffix, conversion rows, plan interest, tax rows) that read a card's EMI plan as what you pay. Data only.
- `statement_reader/locate/`: `header` (vocabulary match, stacked labels; a known heading may carry a footnote digit, as in "Date1", unless the line numbers that heading twice), `headerless` (columns from value types), `stops`, `regions`, `span`, `grid_header`.
- `statement_reader/segment/`: `anchors`, `cells`, `attach` (narration by the space between rows, or the nearest anchor), `rows`, `grid_rows`, `sections`, `wrap`.
- `statement_reader/normalize/`: `dates`, `amounts`, `direction`, `roles` (a row's part in an EMI plan), `references`, `rows`, `payments`.
- `statement_reader/metadata/` (labelled facts, issuer, period) and `checks/figures.py` (balance chain, totals, counts) with `checks/tally.py` (what the rows add up to).
- `statement_reader/engine.py`: `read_document(doc) -> Result`, composing `pdf_flow` and `sheet_flow`. No bank names in Python: a guard test enforces it.
- `statement_reader/limits.py`: the limits above.

## Test

- `make test-reader` from the root of the repository runs the tests and ruff. `make test` includes it when `uv` is installed.
- The synthetic files (one per hard layout trait, all invented) are in `tests/synthetic/files/`, with the transactions planted in each under `expected/`. Make them again with `uv run python -m tests.synthetic.make_fixtures`.
- Real statements stay outside the repository. The golden check reads them from the folder `TALARIA_PRIVATE_STATEMENTS` names (`statements/`, `expected/<file>.json`, `passwords.json`), writes nothing there and prints only indexes and counts:

  ```
  TALARIA_PRIVATE_STATEMENTS=<folder> uv run python -m tests.golden.run_golden
  ```

- `TALARIA_PRIVATE_STATEMENTS=<folder> make check-private` looks for identifiers from those statements (its `denylist.txt`) in the files of the repository.
