# Talaria draws the page itself

Resumes are typeset by Typst, used as a library inside the module, with bundled fonts and nothing read from disk or the network. The tool this replaces ran a Python program and two PDF tools, and had AI cut and stretch lines until a page fitted, which cost most of its time and money.

Drawing in the process tells Talaria where each line lies, so code fits the page, and a line can be clicked. The user's text goes in as data, never as markup.

## Considered options

- **The installed Python program**: a prerequisite outside Talaria, and a second for every try at fitting.
- **Printing a web page to PDF**: differs by system, and gives no line positions to the engine.
- **A PDF library with layout of our own**: smaller, but line breaking, kerning and links would be ours to get right.

## Consequences

- A large dependency and a slower first build. The production Android app does not carry it: only the Mac runs the module.
