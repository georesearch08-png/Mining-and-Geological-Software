#!/usr/bin/env python3
"""Bangun satu file HTML mandiri: dist/Nugget-Wolf-<versi>.html (WASM di-gzip lalu base64 di dalam halaman)."""
import base64, gzip, pathlib, re, subprocess, sys

AKAR = pathlib.Path(__file__).resolve().parent.parent


def main():
    subprocess.run(["cargo", "build", "--locked", "--profile", "web", "--target", "wasm32-unknown-unknown", "-p", "nw-app", "--target-dir", "target"], cwd=AKAR, check=True)
    keluar = AKAR / "target" / "web-bindgen"
    subprocess.run(["wasm-bindgen", "--target", "no-modules", "--no-typescript", "--out-dir", keluar, AKAR / "target/wasm32-unknown-unknown/web/NuggetWolf.wasm"], check=True)
    versi = re.search(r'^version = "(.+)"', (AKAR / "nw-app/Cargo.toml").read_text(encoding="utf-8"), re.M)[1]
    wasm = (keluar / "NuggetWolf_bg.wasm").read_bytes()
    js = (keluar / "NuggetWolf.js").read_text(encoding="utf-8")
    assert "</script" not in js
    isi = {
        "@VERSI@": versi,
        "@IKON@": base64.b64encode((AKAR / "nw-app/ikon.png").read_bytes()).decode(),
        "@JS@": js,
        "@WASM@": base64.b64encode(gzip.compress(wasm, 9, mtime=0)).decode(),
    }
    html = (AKAR / "web/templat.html").read_text(encoding="utf-8")
    html = re.sub("|".join(isi), lambda m: isi[m[0]], html)
    berkas = AKAR / "dist" / f"Nugget-Wolf-{versi}.html"
    berkas.parent.mkdir(exist_ok=True)
    berkas.write_text(html, encoding="utf-8", newline="\n")
    print(f"{berkas} ({berkas.stat().st_size / 1e6:.1f} MB, wasm {len(wasm) / 1e6:.1f} MB)")


if __name__ == "__main__":
    sys.exit(main())
