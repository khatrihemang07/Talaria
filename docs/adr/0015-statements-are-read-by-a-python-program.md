# Statements are read by a Python program that uv sets up

Statements are read by `helpers/statement-reader`, a Python program proven on every bank, card and payment file the user had in the app this replaces. It has no code for any one bank. Talaria starts it once for each file, gives it the file and the saved passwords on its standard input and reads JSON from its output, as its `CONTRACT.md` says. It is part of the app as source; `uv` installs its pinned libraries into the module's own folder when the module is first turned on, which needs the internet once.

## Considered options

- **Reading PDFs in Rust**: rejected for now. About 3,300 lines would be written again on a weaker library for words and their places, for no gain the user sees.
- **AI reading the statements**: rejected. Whole statements would leave the Mac, and a wrong amount is hard to notice.
- **Shipping Python and its libraries inside the app**: rejected. PyMuPDF is under the AGPL, and the app would grow by about 110 MB.

## Consequences

- `uv` is a prerequisite of the module.
- A file is untrusted input: the program runs apart, with a time limit, and a crash is that file's alone.
- What it reads is kept as it was printed. Names, categories and transfers are worked out in Rust, so that better rules improve old statements without reading them again.
