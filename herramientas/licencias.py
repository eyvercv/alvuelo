"""Junta en LICENCIAS-TERCEROS.txt las licencias de todo lo que se reparte con Alvuelo.
Uso: python -X utf8 herramientas/licencias.py   (cada vez que cambien las dependencias)"""
import collections, json, pathlib, subprocess

ROOT = pathlib.Path(__file__).resolve().parent.parent
run = lambda *a: subprocess.run(a, cwd=ROOT, capture_output=True, text=True, encoding="utf8", check=True).stdout
TARGET = "x86_64-pc-windows-msvc"
meta = json.loads(run("cargo", "metadata", "--format-version", "1", "--filter-platform", TARGET))
used = set(run("cargo", "tree", "--workspace", "-e", "normal", "--target", TARGET, "--prefix", "none", "-f", "{p}").split("\n"))
used = {tuple(l.split()[:2]) for l in used if l}

texts, bare = collections.defaultdict(list), []
for p in sorted(meta["packages"], key=lambda p: p["name"]):
    if (p["name"], "v" + p["version"]) not in used or p["source"] is None:
        continue
    name = f'{p["name"]} {p["version"]} ({p["license"] or "ver archivo"})'
    folder = pathlib.Path(p["manifest_path"]).parent
    files = [f for f in folder.iterdir() if f.is_file() and f.name.upper().startswith(("LICENSE", "LICENCE", "COPYING", "NOTICE", "UNLICENSE"))]
    if not files:
        bare.append(name)
    for f in files:
        texts[f.read_text("utf8", "replace").strip()].append(name)

out = ["Alvuelo incluye material de terceros. Estos son sus avisos y licencias.", ""]
for f in sorted((ROOT / "licencias").iterdir()) + sorted((ROOT / "app/resources/fonts").glob("*.txt")):
    out += ["=" * 78, f.stem, "=" * 78, f.read_text("utf8").strip(), ""]
for text, names in texts.items():
    out += ["=" * 78, *sorted(set(names)), "=" * 78, text, ""]
if bare:
    out += ["=" * 78, "Sin archivo de licencia en su paquete; se usan con la licencia que declaran:", *bare, ""]
(ROOT / "LICENCIAS-TERCEROS.txt").write_text("\n".join(out), "utf8", newline="\n")
print(len(used), "paquetes,", len(texts), "textos,", len(bare), "sin archivo")
