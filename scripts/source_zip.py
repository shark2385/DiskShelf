"""Build a source-only handoff and check the extracted tree independently."""
import hashlib
import json
import os
from pathlib import Path
import re
import subprocess
import sys
import tempfile
import zipfile

BASE = Path(__file__).resolve().parent.parent
FOLDERS = {
    ".github", "assets", "public", "src", "src-tauri", "engine", "safety",
    "docs", "release-kit", "scripts", "tests", "packaging",
}
ROOT = {
    "LICENSE", "THIRD_PARTY_LICENSES.txt", "package-lock.json", "package.json",
    ".gitignore", ".prettierrc.json", "index.html", "tsconfig.json", "vite.config.ts",
    "eslint.config.js", "playwright.config.ts", ".gitattributes",
}
SKIP = {
    "node_modules", "target", "dist", "gen", ".git", "__pycache__", "test-results",
    ".idea", ".vscode", ".cache", "coverage", ".pytest_cache",
}
EXT = {
    ".js", ".ts", ".tsx", ".mjs", ".py", ".css", ".rs", ".md", ".lock", ".sql",
    ".toml", ".json", ".manifest", ".yml", ".yaml", ".svg", ".png", ".gif", ".ico", ".wxs", ".nsi", ".sh", ".ps1", ".txt",
}
SECRET = re.compile(rb"(?:gh[pousr]_[A-Za-z0-9]{30,}|github_pat_[\w]{35,}|sk-[A-Za-z0-9_-]{32,}|AKIA[A-Z0-9]{16}|-----BEGIN [A-Z ]*PRIVATE KEY-----)")

def manifest():
    files = []
    for folder, dirs, names in os.walk(BASE):
        rel = Path(folder).relative_to(BASE)
        dirs[:] = [d for d in dirs if d not in SKIP and (rel.parts or d in FOLDERS)]
        if any((Path(folder)/d).is_symlink() for d in dirs):
            raise ValueError("Unexpected directory link")
        for name in names:
            path = rel/name
            if not rel.parts and name not in ROOT and path.suffix != ".md":
                continue
            if rel.parts and path.suffix not in EXT:
                raise ValueError(f"Unreviewed extension in {path}")
            src = BASE/path
            if src.is_symlink() or not src.stat().st_size or name.startswith(".env"):
                raise ValueError(f"Unsafe or empty entry {path}")
            if path.suffix not in {".png", ".gif", ".ico"} and SECRET.search(src.read_bytes()):
                raise ValueError(f"Possible credential in {path}")
            files.append(path)
    return sorted(files)

def main():
    version = json.loads((BASE/"package.json").read_text())["version"]
    out = Path(sys.argv[1] if len(sys.argv)>1 else BASE.parent).resolve()
    out.mkdir(parents=True, exist_ok=True)
    dest = out/f"DiskShelf-v{version}-source.zip"
    files = manifest()
    with tempfile.TemporaryDirectory(dir=out) as tmp:
        test = Path(tmp)/dest.name
        with zipfile.ZipFile(test, "w", compression=zipfile.ZIP_DEFLATED, compresslevel=9) as archive:
            for path in files:
                name = "DiskShelf/"+path.as_posix()
                info = zipfile.ZipInfo(name, (2026, 1, 1, 0, 0, 0))
                info.create_system = 3
                info.external_attr = 0o100644 << 16
                archive.writestr(info, (BASE/path).read_bytes(), zipfile.ZIP_DEFLATED, 9)
        with zipfile.ZipFile(test) as archive:
            if archive.testzip() is not None:
                raise ValueError("CRC mismatch")
            archive.extractall(tmp)
        root = Path(tmp)/"DiskShelf"
        compare = sorted(p.relative_to(root) for p in root.rglob("*") if p.is_file())
        if files != compare or any((root/p).read_bytes() != (BASE/p).read_bytes() for p in files):
            raise ValueError("Extracted tree differs from source")
        for p in [".gitignore", "engine/tests/index.rs", "src-tauri/tests/service.rs",
                  "safety/src/operations/tests.rs", ".github/scripts/licenses.mjs",
                  "src-tauri/permissions/native.toml", "assets/demo/tour.gif", ".gitattributes",
                  "packaging/smoke-windows.ps1", "INSTALL.zh-CN.md", "packaging/preview.wxs",
                  "packaging/setup.nsi", "src-tauri/examples/qa_bridge.rs", "src/Weather.tsx", "src/weather.css",
                  "src-tauri/src/weather.rs", "src-tauri/src/actions.rs", "safety/src/operations/managed.rs", "tests/bridge.ts"]:
            if not (root/p).is_file():
                raise ValueError(f"Missing {p}")
        subprocess.run(["node", ".github/scripts/check-docs.mjs"], cwd=root, check=True)
        digest = hashlib.sha256(test.read_bytes()).hexdigest()
        os.replace(test, dest)
    Path(str(dest)+".sha256").write_text(f"{digest}  {dest.name}\n", encoding="ascii")
    print(dest.name, len(files), "files", dest.stat().st_size, "bytes", digest)

if __name__ == "__main__":
    main()
