"""Build a static site from the tested HTML guide, without exporting the source tree."""
import argparse
import re
import shutil
import subprocess
from pathlib import Path
from urllib.parse import unquote, urlsplit

ROOT = Path(__file__).resolve().parents[2]
HERE = ROOT / "tools/site"
BOOK = ROOT / "target/tutorial"


def sample(chapter, label, selected):
    page = (BOOK / f"{chapter}.html").read_text(encoding="utf-8")
    def block(kind):
        return re.search(f'<pre class="language-{kind}"><code>(.*?)</code></pre>',
                         page, re.S)[1]
    return (f'<input type="radio" name="sample" id="ch{chapter}"{selected}>'
            f'<label for="ch{chapter}">{label}</label>'
            f'<div class="sample"><pre><code>{block("bija")}</code></pre>'
            f'<div class="output"><small>実行結果</small><pre><code>{block("output")}</code></pre></div></div>')


def with_icon(html, prefix=""):
    # Keep paths relative so the site also works under the repository subdirectory.
    icons = (f'<link rel="icon" href="{prefix}favicon.png" type="image/png" sizes="64x64">\n'
             f'<link rel="icon" href="{prefix}favicon.svg" type="image/svg+xml" sizes="any">\n')
    return html.replace("</head>", icons + "</head>", 1)


def build(dest, intro):
    if dest.exists() and any(dest.iterdir()):
        raise SystemExit(f"空の出力先を指定してください: {dest}")
    for args in (["test", "--example", "tutorial"], ["run", "--example", "tutorial", "--", "--html"]):
        subprocess.run(["cargo", args[0], "--locked", *args[1:]], cwd=ROOT, check=True)
    dest.mkdir(parents=True, exist_ok=True)
    (dest / ".nojekyll").touch()
    shutil.copyfile(BOOK / "logo.png", dest / "logo.png")
    shutil.copyfile(HERE / "site.css", dest / "site.css")
    for asset in ("favicon.png", "favicon.svg"):
        shutil.copyfile(HERE / asset, dest / asset)
    numbers = sorted(p.stem for p in (ROOT / "docs/tutorial").glob("[0-9][0-9].md"))
    home = (HERE / "index.html").read_text(encoding="utf-8")
    home = home.replace("<!--samples-->", "".join([
        sample("01", "Hello", ""), sample("06", "関数", " checked"), sample("11", "for", "")]))
    if intro:
        home = home.replace("<!--start-->", '<a class="cta" href="#design">設計思想を読む ↓</a>')
    else:
        home = home.replace("<!--nav-->", '<a href="tutorial/README.ja.html">ツアー</a>')
        home = home.replace("<!--start-->", '<a class="cta" href="tutorial/00.ja.html">ツアーを始める →</a>')
        chapters = [("00", "Bija の特徴"), ("01", "Hello, World!"), ("06", "関数"), ("09", "when"),
                    ("17", "スライス"), ("24", "所有権の移動"), ("32", "ジェネリクスと型制約")]
        links = "".join(f'<a class="line" href="tutorial/{n}.ja.html"><span>{n}　{title}</span>→</a>'
                        for n, title in chapters)
        home = home.replace("<!--guide-->", f'<section id="guide"><p class="eyebrow">TOUR　/　全{len(numbers)}ページ</p>'
                            '<h2>Bija の構文と動作</h2>' + links +
                            '<a class="line" href="tutorial/README.ja.html">ツアーの目次を見る →</a></section>')
        guide = dest / "tutorial"
        guide.mkdir()
        names = ["README", "reference", *numbers]
        for name in names + [n + ".ja" for n in names]:
            page = (BOOK / f"{name}.html").read_text(encoding="utf-8")
            # Private references remain readable text, never links to unavailable files.
            page = re.sub(r'<a href="\.\./[^"]+">(.*?)</a>', r'\1', page)
            page = page.replace('src="logo.png"', 'src="../logo.png"')
            page = page.replace("</nav>", '<a href="../index.html">← Bija</a></nav>', 1)
            (guide / f"{name}.html").write_text(with_icon(page, "../"), encoding="utf-8")
    (dest / "index.html").write_text(with_icon(home), encoding="utf-8")
    for path in dest.rglob("*.html"):
        text = path.read_text(encoding="utf-8")
        for url in re.findall(r'(?:href|src)="([^"]+)"', text):
            link = urlsplit(url)
            if link.scheme == "https" or not link.path:
                continue
            target = (path.parent / unquote(link.path)).resolve()
            if target.is_dir():
                target /= "index.html"
            if dest not in target.parents or not target.is_file():
                raise ValueError(f"{path}: {url}")
    print(dest / "index.html")


if __name__ == "__main__":
    parser = argparse.ArgumentParser()
    parser.add_argument("dest", type=Path)
    parser.add_argument("--intro-only", action="store_true")
    args = parser.parse_args()
    build(args.dest.resolve(), args.intro_only)
