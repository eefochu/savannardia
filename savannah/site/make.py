#!/usr/bin/env python3
"""Puts every page in pages/ into pages/shell.html, and draws the headings in the inflated Instrument Serif.

Needs a Mac with Xcode's swiftc. Run it after changing a page:  python3 make.py
"""
import html, json, pathlib, re, subprocess, tempfile

HERE = pathlib.Path(__file__).parent
INFLATE = 0.059    # the round stroke, a share of the size (WelcomeSerif.inflate)
TRACKING = -0.006  # between letters (WelcomeSerif.looser)
MODES = {"fps": "frame rate", "canvas": "canvas size", "viewport": "viewport"}  # what has to be the same to compare


def left_out(name, result, reference):
    """Why a browser isn't in a chart, from the numbers themselves."""
    if result.get("fps") != reference.get("fps"):
        return (f"{name} targeted {result.get('fps')} fps and savannardia {reference.get('fps')}, "
                "so its score is only in the data.")
    for key, called in MODES.items():
        if result.get(key) != reference.get(key):
            return f"{name} ran with another {called}, so its score is only in the data."
    more = "higher" if result["score"] > reference["score"] else "the same"
    return f"{name} scored {more}: {result['score']:,.2f}."


def browserbench():
    """Show the head-to-head wins, with every score available in bench.json."""
    data = json.loads((HERE / "bench.json").read_text())
    output = []
    for test in data["tests"]:
        scores = test["results"]
        reference = scores["savannardia"]
        score = reference["score"]
        wins = [name for name, result in scores.items()
                if result["score"] < score and all(result.get(k) == reference.get(k)
                                                   for k in MODES)]
        if not wins:
            continue
        title = html.escape(test["name"])
        url = html.escape(test["url"], quote=True)
        output.append(f'<figure class="race"><figcaption><a href="{url}">{title}</a>'
                      f'<span>{html.escape(test["about"])}</span></figcaption>')
        output.append("<dl>")
        for name in ["savannardia", *wins]:
            value = scores[name]["score"]
            width = f"calc(24px + {value / score:.5f} * (100% - 126px))"
            output.append(
                f'<div><dt>{html.escape(name)}</dt>'
                f'<dd><i style="width:{width}"><svg aria-hidden="true">'
                f'<use href="#pixel-sun"/></svg></i><span>{value:,.2f}</span></dd></div>'
            )
        output.append("</dl>")
        notes = [left_out(name, result, reference) for name, result in scores.items()
                 if name != "savannardia" and name not in wins]
        if notes:
            output.append(f'<p class="render-mode">{html.escape(" ".join(notes))}</p>')
        output.append("</figure>")
    return "\n".join(output)


shell = (HERE / "pages/shell.html").read_text()
built = {}
for path in sorted((HERE / "pages").glob("*.html")):
    if path.name == "shell.html":
        continue
    head, main = path.read_text().split("\n---\n", 1)
    if path.name == "benchmarks.html":
        main = main.replace("{{browserbench}}", browserbench())
    page = shell.replace("{{head}}", head).replace("{{main}}", main.strip())
    page = page.replace(f'<a href="{path.name}">', f'<a href="{path.name}" aria-current="page">')
    if path.name == "index.html":
        page = page.replace('href="index.html#', 'href="#').replace('class="name" href="index.html"', 'class="name" href="#top"')
    built[path.name] = page

HEADING = r"<(h[12]|strong)>(.+?)</\1>"
texts = list(dict.fromkeys(m[2] for page in built.values() for m in re.finditer(HEADING, page)))
with tempfile.TemporaryDirectory() as tmp:
    tool = f"{tmp}/letters"
    subprocess.run(["swiftc", "-swift-version", "5", str(HERE / "letters.swift"), "-o", tool], check=True)
    out = subprocess.run([tool, str(HERE / "fonts/InstrumentSerif-Regular.ttf"), str(TRACKING)],
                         input="".join(text + "\n" for text in texts), capture_output=True, text=True, check=True).stdout
drawings = dict(zip(texts, json.loads(out)))


def draw(match):
    tag, text = match[1], match[2]
    drawn, n = "", 0
    for word in drawings[text]:
        paths = "".join(f'<path style="--n:{n + i}" d="{d}"/>' for i, d in enumerate(word["letters"]))
        n += len(word["letters"])
        drawn += (f'<span class="word" aria-hidden="true" style="width:{word["wide"] / 1000:.4f}em;margin-right:{word["gap"] / 1000:.4f}em">'
                  f'<svg viewBox="0 -760 {word["wide"]:.1f} 760">{paths}</svg></span>')
    return f'<{tag} style="--inflate:{INFLATE * 1000:g}"><span class="read">{text}</span>{drawn}</{tag}>'


for name, page in built.items():
    (HERE / name).write_text(re.sub(HEADING, draw, page))
print(f"{', '.join(built)}: {len(texts)} headings drawn")
