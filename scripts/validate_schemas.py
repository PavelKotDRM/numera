# /// script
# requires-python = ">=3.10"
# dependencies = ["jsonschema>=4.23,<5"]
# ///
"""Validate the public schemas independently of the Rust serializer.

Run after cargo build --locked --bin numera, or pass the path to a built binary.
"""
import csv
import json
import os
from pathlib import Path
import subprocess
import sys

from jsonschema import Draft202012Validator

ROOT = Path(__file__).resolve().parents[1]
PROGRAM = Path(sys.argv[1]).resolve() if len(sys.argv) > 1 else (
    ROOT / "target/debug" / ("numera.exe" if os.name == "nt" else "numera")
)


def examples(catalog):
    locales = [language["locale"] for language in catalog["languages"]]
    profiles = {(entry["locale"], entry["kind"], profile["form"]): profile["parse"]
                for entry in catalog["entries"] for profile in entry["profiles"]}
    with (ROOT / "tests/fixtures/golden.tsv").open(encoding="utf-8") as file:
        for row in csv.DictReader(file, delimiter="\t"):
            for locale in locales:
                if row[locale] == "—":
                    continue
                q = dict(locale=locale, kind=row["kind"], form=row["form"], input=row["input"])
                if locale == "ru-RU" and (q["form"] in ("ordinal", "mixed") or q["kind"] == "ordinal"):
                    q["context"] = {"profile": "citation"}
                yield q, row[locale]
                if profiles[locale, row["kind"], q["form"]]:
                    yield dict(q, direction="parse", input=row[locale]), row["value"]
                if q["form"] == "words" and (locale, row["kind"], "numeric") in profiles:
                    yield dict(q, form="numeric", context={}), row["value"]
    with (ROOT / "tests/fixtures/notation.tsv").open(encoding="utf-8") as file:
        for row in csv.DictReader(file, delimiter="\t"):
            for locale in locales:
                for source, target in (("latex", "mathml"), ("mathml", "latex")):
                    if (locale, row["kind"], target) not in profiles:
                        continue
                    yield dict(locale=locale, kind=row["kind"], form=target,
                               input=row[source], syntax=source), row[target]


def main():
    schemas = json.loads(subprocess.check_output([PROGRAM, "schema"]))
    for key in ("request", "response"):
        Draft202012Validator.check_schema(schemas[key])
    req = Draft202012Validator(schemas["request"])
    reply = Draft202012Validator(schemas["response"])
    catalog = json.loads(subprocess.check_output([PROGRAM, "catalog"]))
    good = list(examples(catalog))
    expected_profiles = sum(1 + profile["parse"]
                            for entry in catalog["entries"] for profile in entry["profiles"])
    covered = {(q["locale"], q["kind"], q["form"], q.get("direction", "render")) for q, _ in good}
    assert len(covered) == expected_profiles, (len(covered), expected_profiles)
    base = dict(kind="integer", locale="ru-RU", input="4")
    typed = dict(kind="decimal", locale="en-US", input={"f32": 1.125})
    good.extend([
        (base, "четыре"),
        (dict(base, ui_language="en-US"), "четыре"),
        (dict(base, ui_language="ru-RU", locale="zh-CN"), "四"),
        (dict(base, ui_language="zh-CN", locale="en-US"), "four"),
        (dict(base, syntax="text"), "четыре"),
        (dict(base, kind="expression", syntax="mathml", input="<math><mn>4</mn></math>"), "четыре"),
        (dict(base, kind="expression", syntax="latex", direction="parse", input="икс плюс два"), "x+2"),
        (dict(base, input=4), "четыре"),
        (dict(typed, float=dict(policy="fixed", places=2)), "one point one two"),
        (dict(typed, input={"f64": -0.0}), "minus zero"),
        (dict(base, kind="expression", syntax="latex", input=r"\frac{1}{3}", form="evaluate"), "1/3"),
        (dict(base, kind="ordinal"), "needs_context"),
        (dict(base, kind="date", input="03/04/2025"), "error"),
    ])
    invalid = [
        dict(base, ui_language="und"),
        dict(base, kind="date", context={"unit": "kg"}),
        dict(base, context={"case": "invalid"}),
        dict(base, context={"animacy": "animate", "case": "nominative"}),
        dict(base, kind="ordinal", context={"gender": "masculine", "number": "plural"}),
        dict(base, locale="zh-CN", context={"gender": "neuter"}),
        dict(base, direction="parse", input=4),
        dict(base, direction="parse", form="numeric"),
        dict(base, locale="en-US", form="collective"),
        dict(base, form="numeric", context={"noun": "стол"}),
        dict(base, form="evaluate"),
        dict(base, kind="date", syntax="text"),
        dict(base, kind="expression", syntax="html"),
        dict(base, kind="expression", direction="parse", form="latex"),
        dict(base, kind="currency", form="mathml"),
        dict(base, unknown="x"),
        dict(base, input=2**63),
        dict(base, input={"f64": 2.5}),
        dict(base, float={"policy": "shortest"}),
        dict(typed, float={"policy": "fixed", "places": 19}),
        dict(typed, float={"policy": "shortest", "places": 2}),
    ]
    for query, _ in good:
        req.validate(query)
    for query in invalid:
        assert not req.is_valid(query), f"Invalid request accepted by schema: {query}"
    cases = good + [(q, "error") for q in invalid]
    lines = "".join(json.dumps(q, ensure_ascii=False) + "\n" for q, _ in cases)
    batch = subprocess.run([PROGRAM, "batch"], input=lines.encode(), stdout=subprocess.PIPE)
    assert batch.returncode == 2, batch.returncode
    for (query, expected), line in zip(cases, batch.stdout.splitlines(), strict=True):
        result = json.loads(line)
        reply.validate(result)
        actual = result.get("text", result["status"])
        assert expected == actual, (query, expected, actual)
    print(f"Draft 2020-12 OK, {len(good)} valid requests, {len(invalid)} rejections, {len(cases)} replies")


if __name__ == "__main__":
    main()
