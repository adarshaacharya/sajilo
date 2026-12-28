#!/usr/bin/env python3
"""Builds data/typing/nepali-words.tsv: the most common words on Nepali
Wikipedia, each with how often it appears.

    curl -LO https://dumps.wikimedia.org/newiki/latest/newiki-latest-pages-articles.xml.bz2
    python3 scripts/build-nepali-words.py newiki-latest-pages-articles.xml.bz2

Only single words and their counts are kept, never sentences. The list is
derived from CC BY-SA 4.0 text and stays under that licence; see
data/typing/README.md.
"""

import bz2
import collections
import pathlib
import re
import sys
import unicodedata

KEEP = 20_000
OUT = pathlib.Path(__file__).resolve().parent.parent / "data/typing/nepali-words.tsv"

MARKUP = [
    re.compile(r"&lt;!--.*?--&gt;", re.S),
    re.compile(r"&lt;ref[^&]*?/&gt;", re.S),
    re.compile(r"&lt;ref.*?&lt;/ref&gt;", re.S),
    re.compile(r"\{\{[^{}]*\}\}", re.S),
    re.compile(r"\{\|.*?\|\}", re.S),
    re.compile(r"\[\[[^\[\]|]*:[^\[\]]*\]\]"),
    re.compile(r"\[\[[^\[\]|]*\|"),
]
WORD = re.compile(r"[\u0900-\u0963\u0970-\u097f\u200c\u200d]+")
# A word is syllables: a vowel or a consonant cluster, then at most one vowel
# sign and one nasal or breath mark. Typos with stray signs do not fit.
SHAPE = re.compile(
    r"(?:(?:[क-ह]\u093c?(?:्[क-ह]\u093c?)*(?:[ा-ौ]|्(?=$))?|[अ-औ])[ँंः]?)+$"
)


def main() -> None:
    counts: collections.Counter[str] = collections.Counter()
    page: list[str] = []
    inside = False
    article = False
    with bz2.open(sys.argv[1], "rt", encoding="utf-8") as dump:
        for line in dump:
            if "<ns>" in line:
                article = "<ns>0</ns>" in line
            if "<text" in line:
                inside = article
                line = line.split(">", 1)[-1]
            if inside:
                page.append(line)
                if "</text>" in line:
                    inside = False
                    text = "".join(page)
                    page.clear()
                    # Templates nest; three passes reach the usual depth.
                    for _ in range(3):
                        for pattern in MARKUP:
                            text = pattern.sub(" ", text)
                    # Once per article at most five times, so a page of
                    # near-identical rows cannot make its words look common.
                    words = collections.Counter(
                        unicodedata.normalize("NFC", w).replace("\u200c", "").replace("\u200d", "")
                        for w in WORD.findall(text)
                    )
                    for word, n in words.items():
                        if SHAPE.match(word):
                            counts[word] += min(n, 5)
    top = sorted(counts.items(), key=lambda item: (-item[1], item[0]))[:KEEP]
    OUT.write_text("".join(f"{word}\t{n}\n" for word, n in top), encoding="utf-8")
    total = sum(counts.values())
    print(f"{len(top)} words, {sum(n for _, n in top) / total:.1%} of the text, least count {top[-1][1]}")


if __name__ == "__main__":
    main()
