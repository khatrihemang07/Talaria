"""Builds app.html from the approved reference plus link.css and link.js. Run after editing any of them."""
from pathlib import Path
here = Path(__file__).parent
s = (here / '../../reference/talaria.html').read_text()
def swap(a, b):
    global s
    assert s.count(a) == 1, (a, s.count(a))
    s = s.replace(a, b)
swap('src="sample-data.js"', 'src="../../reference/sample-data.js"')
swap('</style>\n</head>', (here / 'link.css').read_text() + '</style>\n</head>')
swap('\ninit();\n})();', '\n' + (here / 'link.js').read_text() + "\ninit();\nsend('hello');\n})();")
swap("modules:'modules', 'settings-ai'", "devices:'devices', modules:'modules', 'settings-ai'")
swap('<meta charset="utf-8">', '<meta charset="utf-8"><meta name="darkreader-lock">')
(here / 'app.html').write_text(s)
