#!/usr/bin/env python3
"""Builds the Pivotry Python pack: the official Windows embeddable Python plus wheels, in one zip.

Run on any computer with Python 3.9+ and internet (CI runs it on windows-latest):

    python tools/python_pack/build_pack.py --python 3.12.8 --out dist/python-pack

Result, two files:
  <out>/Pivotry-Python-Pack-win64.zip holds one folder, `python/`, with python.exe, Lib/site-packages and pack.json.
  Unpack it as <data folder>/python (next to the app). Tests, headers and other developer files are left out.
  <out>/Pivotry-Python-Statistics-Addon-win64.zip holds the wheels of requirements-addon.txt that the pack does not
  already have. The user adds them in the app (Settings, Python packages, "Add from folder").

Only the standard library is used here. Nothing is installed on the build machine.
"""
import argparse, hashlib, json, os, re, shutil, subprocess, sys, tempfile, urllib.request, zipfile

HERE = os.path.dirname(os.path.abspath(__file__))
PACK_FORMAT = 1  # must match PACK_FORMAT in src/python/pack.rs
# Never needed to run a script: tests, type stubs, C headers and sources, link libraries, and the parts of pyarrow for
# servers and cloud storage (the app works offline).
NOT_NEEDED = re.compile(r"(^|/)tests?/|(^|/)include/|\.(pyi|pxd|pyx|h|hpp|c|cpp|cc|f90|lib|pdb|a)$|^pyarrow/[^/]*(flight|substrait|_s3)")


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
        z.extractall(site, [n for n in z.namelist() if ".dist-info/" in n or not NOT_NEEDED.search(n)])


def required(file):
    """The library names in a requirements file."""
    with open(os.path.join(HERE, file)) as f:
        return [re.split(r"[<>=!~ ]", l.strip())[0].lower() for l in f if l.strip() and not l.startswith("#")]


def pip_download(mm, files, dest, find_links=None):
    cmd = [sys.executable, "-m", "pip", "download", "--only-binary=:all:", "--platform", "win_amd64",
           "--python-version", mm, "--implementation", "cp", "--abi", "cp" + mm.replace(".", ""), "-d", dest]
    if find_links:
        cmd += ["--no-index", "--find-links", find_links]
    for f in files:
        cmd += ["-r", os.path.join(HERE, f)]
    subprocess.check_call(cmd)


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

    # Both sets are resolved together first, so the add-on's versions fit the pack's. The pack's own wheels are then
    # picked from that set; what is left over is the add-on.
    every = a.wheels or os.path.join(work, "wheels")
    if not a.wheels:
        pip_download(mm, ["requirements.txt", "requirements-addon.txt"], every)
    base = os.path.join(work, "base")
    pip_download(mm, ["requirements.txt"], base, find_links=every)
    in_pack = sorted(n for n in os.listdir(base) if n.endswith(".whl"))
    for name in in_pack:
        install_wheel(os.path.join(base, name), site)
    print("installed", len(in_pack), "wheels")
    names = {n.split("-")[0].lower() for n in in_pack}
    addon = sorted(n for n in os.listdir(every) if n.endswith(".whl") and n.split("-")[0].lower() not in names)
    missing = [w for w in required("requirements-addon.txt") if w.replace("-", "_") not in {n.split("-")[0].lower() for n in addon}]
    if missing:
        sys.exit("Not in the add-on: %s. Stopped." % ", ".join(missing))

    versions = dist_info_version(site)
    wanted = required("requirements.txt")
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
    addon_path = os.path.join(out, "Pivotry-Python-Statistics-Addon-win64.zip")
    with zipfile.ZipFile(addon_path, "w", zipfile.ZIP_STORED) as z:  # wheels are zips already
        for name in addon:
            z.write(os.path.join(every, name), "statistics-addon/" + name)
        z.writestr("statistics-addon/README.txt",
                   "scipy, statsmodels and scikit-learn for the Pivotry Python pack.\r\n"
                   "Unzip this, then in the app: Settings, Python packages, Add from folder, and pick this folder.\r\n")
    print("wrote", addon_path, round(os.path.getsize(addon_path) / 1e6, 1), "MB,", len(addon), "wheels")
    shutil.rmtree(work, ignore_errors=True)


if __name__ == "__main__":
    main()
