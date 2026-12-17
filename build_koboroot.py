#!/usr/bin/env python3
"""Package Kobo installers:
1) outputs/KoboRoot.tgz     (universal all-device Kobo drag-and-drop installer)
2) outputs/InkLyrics-lite.zip (minimal ~600 KB overlay for Kobo with KOReader + NickelMenu)

Layout inside KoboRoot.tgz (extracted at / by Kobo firmware update):
  ./usr/local/Kobo/imageformats/libnm.so             (NickelMenu v0.6.0)
  ./mnt/onboard/.adds/nm/doc                         (NickelMenu docs)
  ./mnt/onboard/.adds/nm/inklyrics                   (InkLyrics menu entry, preserves existing nm/config)
  ./mnt/onboard/.adds/alpine/inklyrics               (static ARMv7 musl binary)
  ./mnt/onboard/.adds/alpine/inklyrics.sh            (launcher script, LF)
  ./mnt/onboard/.adds/alpine/fbink                   (FBInk ARM binary from KOReader release)
  ./mnt/onboard/.adds/alpine/fonts/NotoSansCJKsc-Regular.otf
  ./mnt/onboard/.adds/alpine/fonts/NotoSans-Bold.ttf
  ./mnt/onboard/.adds/alpine/fonts/DroidSansMono.ttf

Layout inside InkLyrics-lite.zip (extract directly to Kobo USB root /mnt/onboard):
  .adds/nm/inklyrics
  .adds/alpine/inklyrics
  .adds/alpine/inklyrics.sh
"""

from __future__ import annotations

import argparse
import io
import os
import shutil
import struct
import subprocess
import tarfile
import time
import urllib.request
import zipfile
import zlib
from pathlib import Path

ROOT = Path(__file__).resolve().parent
CACHE_DIR = ROOT / ".cache_deps"
OUT_DIR = ROOT / "outputs"
ARM_BIN = ROOT / "kobo" / "target" / "armv7-unknown-linux-musleabihf" / "release" / "inklyrics"

NICKELMENU_URL = "https://github.com/pgaskin/NickelMenu/releases/download/v0.6.0/KoboRoot.tgz"
KOREADER_URL = "https://github.com/koreader/koreader/releases/download/v2026.07.1/koreader-kobo-v2026.07.1.zip"

KOREADER_NEEDED = {
    "koreader/fbink": "fbink",
    "koreader/fonts/noto/NotoSansCJKsc-Regular.otf": "NotoSansCJKsc-Regular.otf",
    "koreader/fonts/noto/NotoSans-Bold.ttf": "NotoSans-Bold.ttf",
    "koreader/fonts/droid/DroidSansMono.ttf": "DroidSansMono.ttf",
}

NM_CONFIG_CONTENT = (
    "menu_item :main    :InkLyrics :cmd_spawn :quiet:/mnt/onboard/.adds/alpine/inklyrics.sh\n"
    "menu_item :library :InkLyrics :cmd_spawn :quiet:/mnt/onboard/.adds/alpine/inklyrics.sh\n"
    "menu_item :reader  :InkLyrics :cmd_spawn :quiet:/mnt/onboard/.adds/alpine/inklyrics.sh\n"
)


def build_arm_binary() -> None:
    env = os.environ.copy()
    if Path("D:/Develop/cargo/bin").is_dir():
        env.setdefault("CARGO_HOME", "D:/Develop/cargo")
        env.setdefault("RUSTUP_HOME", "D:/Develop/rustup")
        env["PATH"] = f"D:/Develop/cargo/bin{os.pathsep}{env.get('PATH', '')}"
    print("[1/4] Building inklyrics (armv7-unknown-linux-musleabihf release)...")
    subprocess.run(
        ["cargo", "build", "--release", "--target", "armv7-unknown-linux-musleabihf"],
        cwd=ROOT / "kobo",
        env=env,
        check=True,
    )


def ensure_nickelmenu() -> tuple[Path, Path]:
    libnm = CACHE_DIR / "libnm.so"
    nm_doc = CACHE_DIR / "nm_doc"
    if libnm.exists() and nm_doc.exists():
        return libnm, nm_doc

    print("[2/4] Downloading NickelMenu v0.6.0 KoboRoot.tgz...")
    tgz_path = CACHE_DIR / "NickelMenu-v0.6.0-KoboRoot.tgz"
    with urllib.request.urlopen(NICKELMENU_URL, timeout=60) as resp, open(tgz_path, "wb") as out:
        shutil.copyfileobj(resp, out)

    with tarfile.open(tgz_path, "r:gz") as tf:
        for member in tf.getmembers():
            if member.name.endswith("/libnm.so"):
                with tf.extractfile(member) as src, open(libnm, "wb") as dst:
                    shutil.copyfileobj(src, dst)
            elif member.name.endswith("/doc"):
                with tf.extractfile(member) as src, open(nm_doc, "wb") as dst:
                    shutil.copyfileobj(src, dst)

    assert libnm.exists() and nm_doc.exists(), "Failed to extract NickelMenu files"
    return libnm, nm_doc


def _http_range(url: str, start: int, end: int) -> bytes:
    req = urllib.request.Request(url, headers={"Range": f"bytes={start}-{end}"})
    with urllib.request.urlopen(req, timeout=60) as resp:
        return resp.read()


def ensure_koreader_deps() -> dict[str, Path]:
    resolved = {k: CACHE_DIR / v for k, v in KOREADER_NEEDED.items()}
    if all(p.exists() for p in resolved.values()):
        return resolved

    print("[3/4] Fetching FBInk & default CJK fonts from KOReader release (HTTP Range)...")
    req = urllib.request.Request(KOREADER_URL, method="HEAD")
    with urllib.request.urlopen(req, timeout=30) as resp:
        final_url = resp.geturl()
        total = int(resp.headers["Content-Length"])

    tail_size = min(total, 512 * 1024)
    tail = _http_range(final_url, total - tail_size, total - 1)
    eocd_off = tail.rfind(b"PK\x05\x06")
    assert eocd_off != -1, "ZIP EOCD not found"
    cd_size, cd_offset = struct.unpack_from("<II", tail, eocd_off + 12)
    rel_cd = cd_offset - (total - tail_size)
    if rel_cd >= 0:
        cd_data = tail[rel_cd : rel_cd + cd_size]
    else:
        cd_data = _http_range(final_url, cd_offset, cd_offset + cd_size - 1)

    pos = 0
    found_entries: dict[str, tuple[int, int, int, int, int]] = {}
    while pos < len(cd_data):
        (sig,) = struct.unpack_from("<I", cd_data, pos)
        if sig != 0x02014B50:
            break
        (method,) = struct.unpack_from("<H", cd_data, pos + 10)
        crc32, comp_size, uncomp_size, fn_len, ex_len, cm_len = struct.unpack_from(
            "<IIIHHH", cd_data, pos + 16
        )
        (local_off,) = struct.unpack_from("<I", cd_data, pos + 42)
        name = cd_data[pos + 46 : pos + 46 + fn_len].decode("utf-8", "replace")
        if name in KOREADER_NEEDED:
            found_entries[name] = (method, crc32, comp_size, uncomp_size, local_off)
        pos += 46 + fn_len + ex_len + cm_len

    for zip_name, dst_path in resolved.items():
        if dst_path.exists():
            continue
        assert zip_name in found_entries, f"Missing {zip_name} in KOReader zip"
        method, crc32, comp_size, uncomp_size, local_off = found_entries[zip_name]
        # Fetch local header + compressed payload (+ small slack for local extra field)
        chunk = _http_range(final_url, local_off, min(total - 1, local_off + 256 + comp_size))
        (lsig,) = struct.unpack_from("<I", chunk, 0)
        assert lsig == 0x04034B50, f"Invalid local header for {zip_name}"
        l_fn_len, l_ex_len = struct.unpack_from("<HH", chunk, 26)
        data_start = 30 + l_fn_len + l_ex_len
        while len(chunk) < data_start + comp_size:
            more = _http_range(
                final_url,
                local_off + len(chunk),
                min(total - 1, local_off + data_start + comp_size - 1),
            )
            chunk += more
        payload = chunk[data_start : data_start + comp_size]
        if method == 0:
            raw = payload
        elif method == 8:
            raw = zlib.decompress(payload, -zlib.MAX_WBITS)
        else:
            raise RuntimeError(f"Unsupported ZIP compression method {method} for {zip_name}")
        assert len(raw) == uncomp_size, f"Size mismatch for {zip_name}"
        assert (zlib.crc32(raw) & 0xFFFFFFFF) == crc32, f"CRC32 mismatch for {zip_name}"
        dst_path.write_bytes(raw)
        print(f"  -> fetched {dst_path.name} ({len(raw):,} bytes)")

    return resolved


def add_tar_bytes(tf: tarfile.TarFile, arcname: str, data: bytes, mode: int, mtime: int) -> None:
    info = tarfile.TarInfo(name=arcname)
    info.size = len(data)
    info.mode = mode
    info.uid = 0
    info.gid = 0
    info.uname = "root"
    info.gname = "root"
    info.mtime = mtime
    tf.addfile(info, io.BytesIO(data))


def add_zip_bytes(zf: zipfile.ZipFile, arcname: str, data: bytes, mode: int, dt: tuple[int, int, int, int, int, int]) -> None:
    info = zipfile.ZipInfo(filename=arcname, date_time=dt)
    info.compress_type = zipfile.ZIP_DEFLATED
    info.create_system = 3  # Unix permissions preserved when extracted on POSIX
    info.external_attr = (mode & 0xFFFF) << 16
    zf.writestr(info, data, compresslevel=9)


def build_lite_zip(
    arm_bin_bytes: bytes,
    launcher_sh: bytes,
    nm_bytes: bytes,
    mtk_handoff_so: bytes,
    mtk_rebind_sh: bytes,
) -> Path:
    OUT_DIR.mkdir(parents=True, exist_ok=True)
    out_zip = OUT_DIR / "InkLyrics-lite.zip"
    dt = time.localtime()[:6]
    with zipfile.ZipFile(out_zip, "w", compression=zipfile.ZIP_DEFLATED, compresslevel=9) as zf:
        add_zip_bytes(zf, ".adds/nm/inklyrics", nm_bytes, 0o644, dt)
        add_zip_bytes(zf, ".adds/alpine/inklyrics", arm_bin_bytes, 0o755, dt)
        add_zip_bytes(zf, ".adds/alpine/inklyrics.sh", launcher_sh, 0o755, dt)
        add_zip_bytes(zf, ".adds/alpine/libkobo-wmt-handoff-v2.so", mtk_handoff_so, 0o755, dt)
        add_zip_bytes(zf, ".adds/alpine/mtk-bt-rebind.sh", mtk_rebind_sh, 0o755, dt)
    size_kb = out_zip.stat().st_size / 1024
    print(f"Done! {out_zip} ({size_kb:.1f} KB)")
    return out_zip


def build_package(skip_build: bool = False, lite_only: bool = False) -> Path:
    CACHE_DIR.mkdir(parents=True, exist_ok=True)
    OUT_DIR.mkdir(parents=True, exist_ok=True)

    if not skip_build:
        build_arm_binary()
    assert ARM_BIN.exists(), f"Missing binary: {ARM_BIN}"

    arm_bin_bytes = ARM_BIN.read_bytes()
    launcher_sh = (ROOT / "inklyrics.sh").read_bytes().replace(b"\r\n", b"\n")
    nm_bytes = NM_CONFIG_CONTENT.encode("utf-8")
    mtk_handoff_so = (ROOT / "mtk-handoff" / "libkobo-wmt-handoff-v2.so").read_bytes()
    mtk_rebind_sh = (ROOT / "mtk-handoff" / "mtk-bt-rebind.sh").read_bytes().replace(b"\r\n", b"\n")

    lite_zip = build_lite_zip(arm_bin_bytes, launcher_sh, nm_bytes, mtk_handoff_so, mtk_rebind_sh)
    if lite_only:
        return lite_zip

    libnm, nm_doc = ensure_nickelmenu()
    ko_deps = ensure_koreader_deps()

    out_tgz = OUT_DIR / "KoboRoot.tgz"
    now = int(time.time())

    print(f"[4/4] Creating {out_tgz} ...")
    with tarfile.open(out_tgz, "w:gz", compresslevel=9) as tf:
        add_tar_bytes(tf, "./usr/local/Kobo/imageformats/libnm.so", libnm.read_bytes(), 0o755, now)
        add_tar_bytes(tf, "./mnt/onboard/.adds/nm/doc", nm_doc.read_bytes(), 0o644, now)
        add_tar_bytes(tf, "./mnt/onboard/.adds/nm/inklyrics", nm_bytes, 0o644, now)
        add_tar_bytes(tf, "./mnt/onboard/.adds/alpine/inklyrics", arm_bin_bytes, 0o755, now)
        add_tar_bytes(tf, "./mnt/onboard/.adds/alpine/inklyrics.sh", launcher_sh, 0o755, now)
        add_tar_bytes(tf, "./mnt/onboard/.adds/alpine/libkobo-wmt-handoff-v2.so", mtk_handoff_so, 0o755, now)
        add_tar_bytes(tf, "./mnt/onboard/.adds/alpine/mtk-bt-rebind.sh", mtk_rebind_sh, 0o755, now)
        add_tar_bytes(
            tf,
            "./mnt/onboard/.adds/alpine/fbink",
            ko_deps["koreader/fbink"].read_bytes(),
            0o755,
            now,
        )
        add_tar_bytes(
            tf,
            "./mnt/onboard/.adds/alpine/fonts/NotoSansCJKsc-Regular.otf",
            ko_deps["koreader/fonts/noto/NotoSansCJKsc-Regular.otf"].read_bytes(),
            0o644,
            now,
        )
        add_tar_bytes(
            tf,
            "./mnt/onboard/.adds/alpine/fonts/NotoSans-Bold.ttf",
            ko_deps["koreader/fonts/noto/NotoSans-Bold.ttf"].read_bytes(),
            0o644,
            now,
        )
        add_tar_bytes(
            tf,
            "./mnt/onboard/.adds/alpine/fonts/DroidSansMono.ttf",
            ko_deps["koreader/fonts/droid/DroidSansMono.ttf"].read_bytes(),
            0o644,
            now,
        )

    size_mb = out_tgz.stat().st_size / (1024 * 1024)
    print(f"Done! {out_tgz} ({size_mb:.2f} MB)")
    return out_tgz


def main() -> None:
    parser = argparse.ArgumentParser(description="Build KoboRoot.tgz and InkLyrics-lite.zip for InkLyrics")
    parser.add_argument("--no-build", action="store_true", help="Skip cargo build step")
    parser.add_argument("--lite-only", action="store_true", help="Only build outputs/InkLyrics-lite.zip")
    args = parser.parse_args()
    build_package(skip_build=args.no_build, lite_only=args.lite_only)


if __name__ == "__main__":
    main()
