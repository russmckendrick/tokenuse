"""Compare our GTK 3 backport with a checksum-verified crates.io archive."""

import hashlib
import sys
import tarfile
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1] / "src-tauri" / "vendor" / "glib"
SHA256 = "233daaf6e83ae6a12a52055f568f9d7cf4671dabb78ff9560ab6da230ce00ee5"


def verify(archive: Path) -> None:
    if hashlib.sha256(archive.read_bytes()).hexdigest() != SHA256:
        raise SystemExit("Expected the published glib 0.18.5 archive")
    expected = set()
    with tarfile.open(archive) as crate:
        for entry in crate:
            if not entry.isfile():
                continue
            name = Path(entry.name).relative_to("glib-0.18.5")
            expected.add(name)
            data = crate.extractfile(entry).read()
            if name == Path("src/variant_iter.rs"):
                data = data.replace(b"let p: *mut libc::c_char", b"let mut p: *mut libc::c_char", 1)
                data = data.replace(b"                &p,", b"                &mut p,", 1)
            local = ROOT / name
            if local.is_symlink() or local.read_bytes() != data:
                raise SystemExit(f"Unexpected change in {name}")
    actual = {p.relative_to(ROOT) for p in ROOT.rglob("*") if p.is_file() or p.is_symlink()}
    if actual != expected:
        raise SystemExit(f"Unexpected vendor files {actual ^ expected}")
    print(f"Verified {len(expected)} files against glib 0.18.5 and gtk-rs-core #1343")


if __name__ == "__main__":
    if len(sys.argv) != 2:
        raise SystemExit("Pass the path to glib-0.18.5.crate")
    verify(Path(sys.argv[1]))
