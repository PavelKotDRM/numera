"""Build the offline HTML/MathML name-to-code-point table.

Use the semicolon-terminated names from Python's standard-library copy of
https://html.spec.whatwg.org/multipage/named-characters.html. The output
contains only sorted names and Unicode scalar values. No DTD is needed.
"""
from argparse import ArgumentParser
from html.entities import html5
from pathlib import Path


TABLE = Path(__file__).resolve().parents[1] / "src/expression/mathml/entities.tsv"


def generate():
    lines = []
    for key, text in sorted(html5.items()):
        if key.endswith(";"):
            name = key[:-1]
            assert name.isascii() and name.isalnum()
            codes = "".join(f"&#x{ord(c):X};" for c in text)
            lines.append(f"{name}\t{codes}\n")
    # Sort by the name alone, including cases like not and notin.
    return "".join(sorted(lines)).encode("ascii")


if __name__ == "__main__":
    parser = ArgumentParser(description=__doc__)
    parser.add_argument("--check", action="store_true")
    args = parser.parse_args()
    table = generate()
    if args.check:
        if TABLE.read_bytes().replace(b"\r\n", b"\n") != table:
            raise SystemExit("Run python scripts/generate_entities.py to update the table")
    else:
        TABLE.write_bytes(table)
    print(f"{len(table.splitlines())} named character references")
