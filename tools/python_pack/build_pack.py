#!/usr/bin/env python3
"""Builds the Pivotry Python pack: the official Windows embeddable Python plus wheels, in one zip.

Run on any computer with Python 3.9+ and internet (CI runs it on windows-latest):

    python tools/python_pack/build_pack.py --python 3.12.8 --out dist/python-pack

Result: <out>/Pivotry-Python-Pack-win64.zip holding one folder, `python/`, with python.exe,
Lib/site-packages and pack.json. Unpack it as <data folder>/python (next to the app).

Only the standard library is used here. Nothing is installed on the build machine.
"""
import argparse, hashlib, json, os, re, shutil, subprocess, sys, tempfile, urllib.request, zipfile

HERE = os.path.dirname(os.path.abspath(__file__))
PACK_FORMAT = 1  # must match PACK_FORMAT in src/python/pack.rs


def sha256(path):
    h = hashlib.sha256()
    with open(path, "rb") as f:
        for block in iter(lambda: f.read(1 << 20), b""):
            h.update(block)
    return h.hexdigest()


def fetch(url, dest):
    print("downloading", url)
    urllib.request.urlretrieve(url, dest)


def patch_pth(py_dir, major_minor):
    """Lets the embeddable Python see Lib/site-packages (it is off by default)."""
    tag = major_minor.replace(".", "")
    lines = ["python%s.zip" % tag, ".", "Lib\\site-packages", "import site"]
    with open(os.path.join(py_dir, "python%s._pth" % tag), "w") as f:
        f.write("\n".join(lines) + "\n")


def install_wheel(wheel, site):
    with zipfile.ZipFile(wheel) as z:
        z.extractall(site)


def dist_info_version(site):
    """name -> version from every *.dist-info folder."""
    found = {}
    for entry in os.listdir(site):
        m = re.match(r"^(.+?)-([^-]+)\.dist-info$", entry)
        if m:
            found[m.group(1).replace("_", "-").lower()] = m.group(2)
    return found


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--python", required=True, help="full version, e.g. 3.12.8")
    ap.add_argument("--out", required=True)
    ap.add_argument("--sha256", default="", help="expected SHA-256 of the embeddable zip (from python.org); a mismatch stops the build")
    ap.add_argument("--wheels", default="", help="folder of ready wheels to use instead of downloading (offline build)")
    a = ap.parse_args()
    mm = ".".join(a.python.split(".")[:2])
    out = os.path.abspath(a.out)
    work = tempfile.mkdtemp(prefix="pypack-")
    py_dir = os.path.join(work, "python")
    site = os.path.join(py_dir, "Lib", "site-packages")
    os.makedirs(site)

    emb = os.path.join(work, "embed.zip")
    fetch("https://www.python.org/ftp/python/%s/python-%s-embed-amd64.zip" % (a.python, a.python), emb)
    got = sha256(emb)
    print("embeddable zip sha256", got)
    if a.sha256 and got.lower() != a.sha256.lower():
        sys.exit("The embeddable Python zip does not match the expected SHA-256. Stopped.")
    with zipfile.ZipFile(emb) as z:
        z.extractall(py_dir)
    patch_pth(py_dir, mm)

    wheels = a.wheels or os.path.join(work, "wheels")
    if not a.wheels:
        os.makedirs(wheels)
        subprocess.check_call([
            sys.executable, "-m", "pip", "download", "--only-binary=:all:", "--platform", "win_amd64",
            "--python-version", mm, "--implementation", "cp", "--abi", "cp" + mm.replace(".", ""),
            "-r", os.path.join(HERE, "requirements.txt"), "-d", wheels,
        ])
    count = 0
    for name in sorted(os.listdir(wheels)):
        if name.endswith(".whl"):
            install_wheel(os.path.join(wheels, name), site)
            count += 1
    print("installed", count, "wheels")

    versions = dist_info_version(site)
    wanted = [l.split(">")[0].split("<")[0].split("=")[0].strip().lower()
              for l in open(os.path.join(HERE, "requirements.txt")) if l.strip() and not l.startswith("#")]
    libs = {}
    for w in wanted:
        v = versions.get(w)
        if not v:
            sys.exit("Library %s did not end up in the pack. Stopped." % w)
        libs[w] = v
    manifest = {"format": PACK_FORMAT, "python": a.python, "platform": "win_amd64",
                "libraries": libs, "all_packages": dict(sorted(versions.items()))}
    with open(os.path.join(py_dir, "pack.json"), "w") as f:
        json.dump(manifest, f, indent=2)

    os.makedirs(out, exist_ok=True)
    zip_path = os.path.join(out, "Pivotry-Python-Pack-win64.zip")
    with zipfile.ZipFile(zip_path, "w", zipfile.ZIP_DEFLATED, compresslevel=9) as z:
        for root, _dirs, files in os.walk(py_dir):
            for fn in files:
                full = os.path.join(root, fn)
                z.write(full, os.path.relpath(full, work))
    print("wrote", zip_path, round(os.path.getsize(zip_path) / 1e6, 1), "MB")
    shutil.rmtree(work, ignore_errors=True)


if __name__ == "__main__":
    main()
