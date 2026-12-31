"""Verify downloaded Numera archives, optionally executing this build's native bins.

Use --native only with this project's trusted build output. Embedded hashes
detect corruption. They do not authenticate the publisher of an archive.
"""
import argparse
from hashlib import sha256
from http.client import HTTPConnection
import json
import os
from pathlib import Path, PurePosixPath
import platform
import queue
import re
import secrets
import subprocess
import tarfile
import tempfile
import threading
import tomllib
import zipfile

ROOT = Path(__file__).resolve().parents[1]
VERSION = tomllib.loads((ROOT / "Cargo.toml").read_text(encoding="utf-8"))["package"]["version"]
BINS = ("numera", "numera-http", "numera-gui")
MANIFEST = "SHA256SUMS.txt"


def require(condition, message):
    if not condition:
        raise ValueError(message)


def contents(path):
    data = {}
    total = 0

    def add(name, size, read):
        nonlocal total
        p = PurePosixPath(name)
        require(not p.is_absolute() and ".." not in p.parts and "\\" not in name
                and ":" not in name and name == p.as_posix(), f"Unexpected path {name}")
        require(name not in data, f"Duplicate entry {name}")
        total += size
        require(total <= 512 * 1024**2, "Uncompressed package exceeds 512 MiB")
        data[name] = read()
        require(len(data[name]) == size, f"Truncated {name}")

    if path.name.endswith(".zip"):
        with zipfile.ZipFile(path) as archive:
            for info in archive.infolist():
                # Windows normalizes backslashes in ZipInfo.filename.
                require(info.orig_filename == info.filename, f"Unexpected path {info.orig_filename}")
                require(not info.is_dir() and (info.external_attr >> 28) in (0, 8), "Not a file")
                add(info.filename, info.file_size, lambda: archive.read(info))
    else:
        prefix = path.name.removesuffix(".tar.gz") + "/"
        with tarfile.open(path, "r:gz") as archive:
            for info in archive:
                require(info.isfile() and info.name.startswith(prefix), f"Invalid member {info.name}")
                name = info.name.removeprefix(prefix)
                if name in BINS:
                    require(info.mode & 0o111, f"Missing executable bit on {name}")
                add(name, info.size, lambda: archive.extractfile(info).read())
    manifest = data.pop(MANIFEST).decode("utf-8")
    expected = "".join(f"{sha256(b).hexdigest()}  {n}\n" for n, b in sorted(data.items()))
    require(expected == manifest, f"Invalid checksum manifest in {path.name}")
    for name in ("README.md", "LICENSE", "CHANGELOG.md", "Docs/api-v1.md",
                 "Docs/ci.md", "Docs/languages.md", "Docs/notation-v1.md", "Docs/examples.html",
                 "Docs/units.html", "Docs/units-ru.md", "Docs/dictionaries-ru.md", "Docs/phones-ru.md",
                 "Docs/server-ru.md", "api/numera.proto",
                 "examples/queries.jsonl", "examples/dictionaries.json"):
        require(name in data, f"Missing {name}")
    require(data["api/numera.proto"].splitlines() == (ROOT / "api/numera.proto").read_bytes().splitlines(),
            "The packaged gRPC contract differs from the build source")
    return data


def server_environment():
    return {k: v for k, v in os.environ.items() if not k.upper().startswith("NUMERA_")}


def server_connection(process):
    log = queue.Queue()
    threading.Thread(target=lambda: log.put(process.stderr.readline()), daemon=True).start()
    banner = log.get(timeout=15).decode()
    match = re.search(r"http://127\.0\.0\.1:(\d+)", banner)
    require(match, f"Server failed to start: {banner}")
    return HTTPConnection("127.0.0.1", int(match[1]), timeout=10)


def smoke_console(binary):
    token = secrets.token_hex(32)
    env = dict(server_environment(), NUMERA_BIND="127.0.0.1:0", NUMERA_TOKEN=token)
    with subprocess.Popen([binary, "console"], env=env, stdin=subprocess.PIPE, stdout=subprocess.PIPE,
                          stderr=subprocess.PIPE) as process:
        try:
            for expected in [64, 11]:
                if expected == 11:
                    process.stdin.write(b"status\nset max_connections 11\ncheck\nrestart\n")
                    process.stdin.flush()
                client = server_connection(process)
                try:
                    client.request("GET", "/v1/catalog", headers={"Authorization": f"Bearer {token}"})
                    result = client.getresponse()
                    require(result.status == 200 and json.load(result)["limits"]["max_connections"] == expected,
                            "Console settings and running server disagree")
                finally:
                    client.close()
            out, err = process.communicate(b"status\nstop\nquit\n", timeout=15)
            require(process.returncode == 0 and out.count(b'"uptime_seconds"') == 2, "Console lifecycle failed")
            require(token.encode() not in out + err, "Console disclosed the session token")
        finally:
            if process.poll() is None:
                process.kill()


def smoke_server(binary, payload, expected, route="/v1/convert"):
    token = secrets.token_hex(32)
    env = dict(server_environment(), NUMERA_BIND="127.0.0.1:0", NUMERA_TOKEN=token)
    process = subprocess.Popen([binary], env=env, stderr=subprocess.PIPE)
    try:
        client = server_connection(process)
        try:
            client.request("GET", "/health")
            unauthorized = client.getresponse()
            unauthorized.read()
            require(unauthorized.status == 401, "Server accepted a request without a token")

            def post(path, body, mime="application/json"):
                client.request("POST", path, body, {"Content-Type": mime, "Authorization": f"Bearer {token}"})
                result = client.getresponse()
                require(result.status == 200, f"Unexpected status on {path}: {result.status}")
                return result.read()

            require(json.loads(post(route, payload)) == expected, "HTTP and CLI disagree")
            rpc = dict(jsonrpc="2.0", method=route.split("/")[-1], params=json.loads(payload), id=17)
            reply = json.loads(post("/v1/rpc", json.dumps(rpc).encode()))
            require(reply == dict(jsonrpc="2.0", id=17, result=expected), "JSON-RPC and CLI disagree")
            if route == "/v1/convert":
                lines = post("/v1/batch", (payload + b"\n") * 2, "application/x-ndjson").splitlines()
                require([json.loads(line) for line in lines] == [expected] * 2, "JSON Lines and CLI disagree")
        finally:
            client.close()
    finally:
        if process.poll() is None:
            process.terminate()
        process.wait(timeout=10)
        process.stderr.close()


def smoke(data, atspi=False):
    suffix = ".exe" if os.name == "nt" else ""
    with tempfile.TemporaryDirectory(prefix="numera-") as temp:
        folder = Path(temp)
        for name in BINS:
            path = folder / (name + suffix)
            path.write_bytes(data[path.name])
            path.chmod(0o755)
        cli = folder / ("numera" + suffix)
        server = folder / ("numera-http" + suffix)

        def run(*args, stdin=b""):
            return subprocess.check_output([cli, *args], input=stdin, cwd=folder, timeout=30)

        require(run("--version").decode().strip() == f"numera {VERSION}", "Unexpected CLI version")
        smoke_console(server)
        for args in (["--version"], ["check", "--bind", "127.0.0.1:0"], ["show"]):
            output = subprocess.check_output([server, *args], env=server_environment(), cwd=folder, timeout=30)
            if args[0] == "--version":
                require(output.decode().strip() == f"numera-http {VERSION}", "Unexpected server version")
            elif args[0] == "show":
                require(json.loads(output)["bind"] == "127.0.0.1:8787", "Unexpected server defaults")
        schema = json.loads(run("schema"))
        for key in ("request", "response"):
            require(schema[key] == json.loads(data[f"api/{key}.schema.json"]), f"Stale {key} schema")
        require(json.loads(run("catalog")) == json.loads(data["api/catalog.json"]), "Stale catalog")
        samples = data["examples/queries.jsonl"]
        replies = run("batch", stdin=samples).splitlines()
        require(len(replies) == len(samples.splitlines()) > 0, "Incorrect batch size")
        require(all(json.loads(line)["status"] == "complete" for line in replies), "Failed sample")
        payload = json.dumps(dict(input="<math><mfrac><mn>1</mn><mn>2</mn></mfrac></math>",
                                  locale="en-US", kind="expression", syntax="mathml", form="latex")).encode()
        response = json.loads(run("request", stdin=payload))
        require(response["text"] == r"\frac{1}{2}", "MathML import failed")
        require(json.loads(run("render", r"\frac{1}{2}+\frac{1}{3}", "-k", "expression",
                               "-f", "evaluate"))["value"] == "5/6", "Exact evaluation failed")
        integral = json.loads(run("render", "∫₀¹ x² dx", "-k", "expression", "-f", "evaluate"))
        require(integral["text"] == "1/3" and integral["evaluation"]["notation"]["latex"] == r"\frac{1}{3}",
                "Integral or answer markup failed")
        require("∫" in integral["notation"]["unicode"], "Missing original Unicode formula")
        require("<int/>" in integral["notation"]["content_mathml"], "Missing semantic integral")
        macro = json.dumps(dict(input=r"\sq{3+4}", locale="ru-RU", kind="expression",
                                form="evaluate", context={"macros": r"\newcommand{\sq}[1]{(#1)^2}",
                                                          "content_profile": "strict"})).encode()
        answer = json.loads(run("request", stdin=macro))
        require(answer["value"] == "49", "Macro expansion failed")
        xml = answer["notation"]["content_mathml"]
        require('<csymbol cd="arith1">power</csymbol>' in xml, "Missing Strict Content power")
        require(json.loads(run("render", xml, "-k", "expression", "--syntax", "content_mathml",
                               "-f", "evaluate"))["value"] == "49", "Semantic round-trip failed")
        smoke_server(server, macro, answer)
        smoke_server(server, payload, response)
        formula = dict(input="x--1/2", kind="expression", locale="ru-RU")
        payload = json.dumps(formula).encode()
        reading = json.loads(run("request", stdin=payload))
        require(reading["text"] == "Икс вычесть минус один разделить на два.",
                "Subtraction and unary minus did not get distinct readings")
        smoke_server(server, payload, reading)
        formula.update(input=reading["text"], direction="parse")
        recovered = json.loads(run("request", stdin=json.dumps(formula).encode()))
        require(reading["ast"] == recovered["ast"], "Formula reading changed the expression")
        mixed = dict(input="x=1,20+2.30", kind="expression", locale="ru-RU", mode="source")
        reading = json.loads(run("request", stdin=json.dumps(mixed).encode()))
        require("1,20" in reading["value"] and "2.30" in reading["value"], "Decimal punctuation lost")
        mixed.update(input=reading["text"], direction="parse")
        payload = json.dumps(mixed).encode()
        recovered = json.loads(run("request", stdin=payload))
        require(reading["ast"] == recovered["ast"], "Decimal reading changed the expression")
        smoke_server(server, payload, recovered)
        for locale, reading in (("ru-RU", "ВП четырнадцать двенадцать М два"),
                                ("en-US", "ВП fourteen twelve М two"), ("zh-CN", "ВП 十四 十二 М 二")):
            text = json.dumps(dict(input="ВП14-12М2", locale=locale, kind="marking")).encode()
            result = json.loads(run("request", stdin=text))
            require(result["text"] == reading, f"Incorrect {locale} marking")
        smoke_server(server, text, result)
        for locale, source, expected, number in [
                ("ru-RU", "+7 (495) 123-04-00 доб. 005",
                 "плюс семь, четыреста девяносто пять, сто двадцать три, ноль четыре, ноль ноль, добавочный ноль ноль пять",
                 "+74951230400;ext=005"),
                ("en-US", "+1 (202) 555-0100",
                 "plus one two zero two five five five zero one zero zero", "+12025550100"),
                ("zh-CN", "+86 138 0013 8000转105", "加八六幺三八零零幺三八零零零转幺零五", "+8613800138000;ext=105")]:
            options = ("-k", "code", "-l", locale, "--set", "purpose=phone")
            spoken = json.loads(run("render", source, *options))
            parsed = json.loads(run("parse", expected, *options))
            require(spoken["text"] == expected and spoken["value"] == parsed["value"] == number,
                    f"Phone number or extension mismatch for {locale}")
        prose = json.dumps(dict(input="ВП14-12М2, α=30°", locale="ru-RU", kind="text")).encode()
        reading = json.loads(run("request", stdin=prose))
        require(reading["text"] == "ВП14-12М2, альфа равна тридцати градусам",
                "Text mode or degree agreement failed")
        smoke_server(server, prose, reading)
        path = folder / "example.json"
        path.write_bytes(data["examples/dictionaries.json"])
        run("check-dictionary", path)
        custom = json.loads(run("render", "ВП14-12М2", "-l", "ru-RU", "-k", "marking", "--dictionary", path))
        require(custom["text"] == "выключатель путевой четырнадцать двенадцать модификация два",
                "Marking dictionary was not applied")
        inline = json.dumps(dict(input="ВП14-12М2", locale="ru-RU", kind="marking",
                                 dictionaries=json.loads(path.read_bytes()))).encode()
        smoke_server(server, inline, custom)
        lookup = json.dumps(dict(locale="zh-CN", query="кВт")).encode()
        found = json.loads(run("units", "кВт", "-l", "zh-CN"))
        require((found["items"][0]["code"], found["items"][0]["name"]) == ("kW", "千瓦"),
                "Unit dictionary is missing localized names")
        smoke_server(server, lookup, found, "/v1/units")
        if atspi:
            from check_atspi import check
            check(folder / "numera-gui")


def verify_linux_dependencies(notices):
    """Check the target-specific Cargo tree recorded in the package index."""
    index = notices.decode("utf-8").partition("\n------------------ [")[0]
    crates = re.findall(r"^([\w-]+) (\d+)\.\S+ \| ", index, re.MULTILINE)
    names = {name for name, _ in crates}
    obsolete = names & {"zvariant", "zvariant_derive", "zbus_names"}
    require(not obsolete, f"Unmaintained Linux dependencies: {sorted(obsolete)}")
    missing = {"accesskit_unix", "atspi", "zbus"} - names
    require(not missing, f"Missing Linux accessibility dependencies: {sorted(missing)}")
    require(all(int(major) >= 6 for name, major in crates if name == "zbus"),
            "The Linux accessibility adapter requires zbus 6 or later")


def verify(path, native, atspi=False):
    require(path.name.startswith(f"Numera-{VERSION}-"), "Package version differs from Cargo.toml")
    data = contents(path)
    source = path.name.endswith("-source.zip")
    if source:
        for name in ("Cargo.toml", "Cargo.lock", "build.rs", "src/lib.rs", "tests/fixtures/notation.tsv",
                     "src/bin/common/mod.rs", "src/bin/http.rs", "src/gui/server.rs", "src/http/server.rs",
                     "src/http/grpc.rs", "src/http/channels.rs", "src/http/calls.rs", "src/http/local.rs",
                     "src/http/config.rs", "tests/server.rs", "tests/server_cli.rs", "scripts/test_ci_build.py",
                     "tests/fixtures/formula_decimal_commas.tsv",
                     "tests/fixtures/content_named_calls.tsv",
                     "tests/fixtures/spoken_eval.tsv", "src/expression/eval/presentation.rs",
                     "tests/fixtures/content.tsv", "tests/content_mathml.rs", "tests/macros.rs",
                     "tests/strict_export.rs", "src/expression/mathml/content/write/strict.rs",
                     "src/expression/mathml/entities.tsv", "scripts/generate_entities.py",
                     "scripts/validate_mathml.ps1",
                     "src/expression/macros.rs", "src/expression/mathml/content/write.rs",
                     "examples/gallery.rs", "examples/gallery.html", "src/gui/samples.rs",
                     "examples/units.rs", "examples/units.html", "src/gui/units.rs",
                     "src/measure/units.tsv", "src/measure/compounds.tsv", "src/measure/okei.tsv",
                     "src/measure/prefixes.tsv", "src/measure/quantity.rs", "src/measure/units/inverse.rs",
                     "src/text.rs", "src/text/angle.rs", "src/text/lex.rs", "src/text/russian.rs", "src/marking.rs",
                     "src/phone.rs", "src/phone/prose.rs", "src/phone/reverse.rs", "src/calendar/time/english.rs",
                     "src/dictionary.rs", "src/dictionary/index.rs", "src/dictionary/pattern.rs",
                     "src/measure/angle.rs", "src/gui/dictionaries.rs", "src/gui/dictionaries/view.rs",
                     "src/gui/dictionaries/storage.rs", "src/gui/navigation.rs", "src/gui/examples.rs",
                     "src/gui/language.rs", "src/calendar/prose.rs",
                     "tests/user_dictionaries.rs", "tests/angles.rs", "tests/phones.rs",
                     "tests/unit_dictionary.rs", "tests/technical_text.rs",
                     "tests/support/reference.rs", "build_support/messages.rs", "src/languages/mod.rs",
                     "locales/en-US.lang", "locales/ru-RU.lang", "locales/zh-CN.lang",
                     ".github/workflows/ci.yml", ".github/workflows/release.yml", ".github/dependabot.yml",
                     "scripts/ci_build.py", "scripts/check_atspi.py", "scripts/verify_package.py"):
            require(name in data, f"Missing source file {name}")
        require(data["Cargo.lock"].replace(b"\r\n", b"\n") ==
                (ROOT / "Cargo.lock").read_bytes().replace(b"\r\n", b"\n"), "Different lock file")
    else:
        suffix = ".exe" if path.suffix == ".zip" else ""
        for name in BINS:
            require(data[name + suffix], f"Missing {name}")
        require(data["THIRD-PARTY-NOTICES.txt"], "Missing license notices")
        if path.name.endswith("-linux-x64.tar.gz"):
            verify_linux_dependencies(data["THIRD-PARTY-NOTICES.txt"])
        if native:
            tag = {"Windows": "windows-x64.zip", "Linux": "linux-x64.tar.gz",
                   "Darwin": "macos-" + ("arm64" if platform.machine() == "arm64" else "x64") + ".tar.gz"}
            require(path.name == f"Numera-{VERSION}-{tag[platform.system()]}", "Not a native package")
            smoke(data, atspi)
    print(f"{path.name} | {len(data)} file hashes verified | SHA-256 {sha256(path.read_bytes()).hexdigest()}")
    return source


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--native", action="store_true", help="Run the packaged CLI and HTTP service")
    parser.add_argument("--atspi", action="store_true", help="Also test the Linux GUI under Xvfb")
    parser.add_argument("packages", nargs="+", type=Path)
    args = parser.parse_args()
    if args.atspi and (not args.native or platform.system() != "Linux"):
        parser.error("--atspi requires --native on Linux")
    sources = [verify(path, args.native, args.atspi) for path in args.packages]
    if args.native:
        require(sources.count(False) == 1, "Expected exactly one native archive")
        if platform.system() == "Linux":
            require(sources.count(True) == 1, "Missing source archive")


if __name__ == "__main__":
    main()
