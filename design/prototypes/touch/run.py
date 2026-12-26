"""PROTOTYPE, throwaway. Builds one page from the repo's own tokens, icons and font, and serves it.

python3 design/prototypes/touch/run.py    then open http://localhost:47840 on the phone or the Mac
"""
import base64, functools, http.server, pathlib, re, subprocess, tempfile
here = pathlib.Path(__file__).parent
repo = here.parents[2]
ui = repo / 'ui/src/lib/design'
font = base64.b64encode((repo / 'ui/node_modules/@fontsource-variable/figtree/files/figtree-latin-wght-normal.woff2').read_bytes()).decode()
icons = re.search(r'ICONS = (\{.*?\n\}) as const', (ui / 'icons.ts').read_text(), re.S).group(1)
page = (here / 'index.html').read_text()
for mark, text in {
    '/*FONT*/': "@font-face{font-family:'Figtree Variable';font-weight:300 900;src:url(data:font/woff2;base64," + font + ")}",
    '/*TOKENS*/': (ui / 'tokens.css').read_text(),
    '/*STYLE*/': (here / 'style.css').read_text(),
    '/*DATA*/': (repo / 'design/reference/sample-data.js').read_text(),
    '/*ICONS*/': 'const ICONS = ' + icons + ';',
    '/*APP*/': (here / 'app.js').read_text(),
}.items():
    page = page.replace(mark, text)
out = tempfile.TemporaryDirectory()
pathlib.Path(out.name, 'index.html').write_text(page)
subprocess.run(['adb', 'reverse', 'tcp:47840', 'tcp:47840'], check=False)
print('http://localhost:47840', flush=True)
http.server.ThreadingHTTPServer(('127.0.0.1', 47840), functools.partial(http.server.SimpleHTTPRequestHandler, directory=out.name)).serve_forever()
