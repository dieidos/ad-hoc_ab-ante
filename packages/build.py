"""Builds the one WebAssembly file that the Node and Python packages carry: `python packages/build.py`.

Same Rust source as the browser module, without JavaScript. The file imports nothing, and names no folder of this computer.

`python packages/build.py --browser` builds the browser module instead, with `wasm-pack`, in `examples/two-devices/pkg` or in the folder named after it. Called by hand,
`wasm-pack` writes the folders of whoever builds, their name included, in the file that a site then serves.
"""
import hashlib
import os
import shutil
import subprocess
import sys
from pathlib import Path

HERE = Path(__file__).resolve().parent
ROOT = HERE.parent
NAME = "ad_hoc_ab_ante.wasm"


def number(data: bytes, at: int):
    """One LEB128 number, and where the next byte is."""
    value = shift = 0
    while True:
        value |= (data[at] & 0x7F) << shift
        shift += 7
        at += 1
        if not data[at - 1] & 0x80:
            return value, at


def sections(data: bytes):
    if data[:8] != b"\0asm\1\0\0\0":
        sys.exit("not a WebAssembly file")
    at = 8
    while at < len(data):
        kind = data[at]
        size, at = number(data, at + 1)
        yield kind, data[at : at + size]
        at += size


def folders():
    """Where cargo and rustc live on this computer."""
    home = Path(os.environ.get("CARGO_HOME", Path.home() / ".cargo"))
    asked = subprocess.run(["rustc", "--print", "sysroot"], cwd=ROOT, check=True, capture_output=True, text=True)
    return home, Path(asked.stdout.strip())


def names_a_folder(data: bytes) -> bool:
    return any(form.encode() in data for path in (*folders(), ROOT, Path.home()) for form in (str(path), path.as_posix()))


def remapped() -> str:
    home, sysroot = folders()
    flags = [f"--remap-path-prefix={ROOT}=.", f"--remap-path-prefix={home}=cargo", f"--remap-path-prefix={sysroot}=rust"]
    return "\x1f".join(flags)


def browser(out: Path) -> None:
    tool = shutil.which("wasm-pack")
    if not tool:
        sys.exit("wasm-pack is missing")
    order = [tool, "build", "crates/ad-hoc-ab-ante-wasm", "--target", "web", "--out-dir", str(out), "--", "--locked"]
    env = {**os.environ, "CARGO_ENCODED_RUSTFLAGS": remapped(), "CARGO_TARGET_DIR": str(ROOT / "target" / "browser")}
    subprocess.run(order, cwd=ROOT, env=env, check=True)
    built = out / "ad_hoc_ab_ante_wasm_bg.wasm"
    data = built.read_bytes()
    if names_a_folder(data):
        built.unlink()
        sys.exit("the file names a folder of this computer: it is removed")
    glue = out / "ad_hoc_ab_ante_wasm.js"
    glue.write_bytes(freed_once(glue.read_bytes().decode()).encode())
    print(f"{built.name}: {len(data)} bytes, sha256 {hashlib.sha256(data).hexdigest()}")


def freed_once(glue: str) -> str:
    """An object freed twice, or after `member` took it: the second time does nothing. As `wasm-bindgen` writes it, the module throws there and
    never gets back the stack of that call: after some hundreds of them, nothing works any more in the page."""
    taken = "    free() {\n        const ptr = this.__destroy_into_raw();\n"
    glue = glue.replace("\r\n", "\n")
    if not glue.count(taken) == glue.count("    free() {") == glue.count("\nexport class ") > 0:
        sys.exit("wasm-bindgen writes `free` in another way: read it again")
    return glue.replace(taken, taken + "        if (ptr === 0) return;\n")


def main() -> None:
    if sys.argv[1:2] == ["--browser"] and len(sys.argv) < 4:
        return browser(Path(*sys.argv[2:]).resolve() if sys.argv[2:] else ROOT / "examples" / "two-devices" / "pkg")
    if sys.argv[1:]:
        sys.exit("unknown: " + " ".join(sys.argv[1:]))
    env = {
        **os.environ,
        "CARGO_ENCODED_RUSTFLAGS": remapped(),
        "CARGO_PROFILE_RELEASE_OPT_LEVEL": "s",
        "CARGO_PROFILE_RELEASE_LTO": "fat",
        "CARGO_PROFILE_RELEASE_CODEGEN_UNITS": "1",
        "CARGO_PROFILE_RELEASE_PANIC": "abort",
        "CARGO_PROFILE_RELEASE_STRIP": "symbols",
        "CARGO_TARGET_DIR": str(ROOT / "target" / "packages"),
    }
    order = ["cargo", "build", "--release", "--locked", "--target", "wasm32-unknown-unknown", "-p", "ad-hoc-ab-ante-abi"]
    subprocess.run(order, cwd=ROOT, env=env, check=True)
    built = ROOT / "target/packages/wasm32-unknown-unknown/release/ad_hoc_ab_ante_abi.wasm"
    data = built.read_bytes()
    if any(kind == 2 and number(body, 0)[0] for kind, body in sections(data)):
        sys.exit("the file imports something: it must need nothing")
    if names_a_folder(data):
        sys.exit("the file names a folder of this computer")
    for to in (HERE / "link" / "node", HERE / "link" / "python" / "ad_hoc_ab_ante_link"):
        shutil.copyfile(built, to / NAME)
    print(f"{NAME}: {len(data)} bytes, sha256 {hashlib.sha256(data).hexdigest()}")


if __name__ == "__main__":
    main()
