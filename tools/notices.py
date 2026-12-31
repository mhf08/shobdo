"""Writes the notices about the libraries that end up in the keyboard, for Windows and for the Mac."""
import json, pathlib, subprocess, sys

package, host, target = {
    "windows": ("bangla_tsf", None, "THIRD-PARTY-NOTICES.txt"),
    "mac": ("mac", "aarch64-apple-darwin", "crates/mac/package/THIRD-PARTY-NOTICES.txt"),
}[sys.argv[1] if len(sys.argv) > 1 else "windows"]
host = host or subprocess.check_output(["rustc", "-vV"], text=True).split("host: ")[1].split()[0]
meta = json.loads(subprocess.check_output(["cargo", "metadata", "--format-version", "1", "--filter-platform", host]))
packages = {p["id"]: p for p in meta["packages"]}
nodes = {n["id"]: n for n in meta["resolve"]["nodes"]}
todo, used = [i for i, p in packages.items() if p["name"] == package], set()
while todo:
    i = todo.pop()
    if i in used:
        continue
    used.add(i)
    todo += [d["pkg"] for d in nodes[i]["deps"] if any(k["kind"] is None for k in d["dep_kinds"])]

ours = {p["id"] for p in meta["packages"] if p["source"] is None}
out = ["Shobdo uses the libraries below. Data and code from Avro Keyboard: see docs/data-sources.md.\n"]
for p in sorted((packages[i] for i in used - ours), key=lambda p: p["name"]):
    out.append(f"{'=' * 78}\n{p['name']} {p['version']}  ({p['license']})\n{p['repository'] or ''}\n{'=' * 78}\n")
    folder = pathlib.Path(p["manifest_path"]).parent
    files = sorted(f for f in folder.iterdir() if f.is_file() and f.name.lower().startswith(("license", "licence", "copying", "notice", "unlicense")))
    if not files:
        out.append("(The package has no license file. See the address above.)\n")
        print("no license file:", p["name"], p["license"])
    out += [f.read_text(encoding="utf-8", errors="replace").strip() + "\n" for f in files]
pathlib.Path(target).write_text("\n".join(out), encoding="utf-8", newline="\n")
print(len(used - ours), "libraries")
