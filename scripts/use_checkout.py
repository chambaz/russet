"""Use a local Russet crate for Cargo projects under a test directory."""
import argparse
import json
from pathlib import Path


def patch_russet(directory: Path, crate: Path) -> None:
    directory = directory.resolve()
    crate = crate.resolve()
    # Keep the path relative when Docker copies the crate with the site.
    if crate.is_relative_to(directory):
        crate = crate.relative_to(directory)
    path = json.dumps(str(crate), ensure_ascii=False)
    config = directory / ".cargo"
    config.mkdir(parents=True)
    with (config / "config.toml").open("x", encoding="utf-8") as file:
        file.write(f"[patch.crates-io]\nrusset = {{ path = {path} }}\n")


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("directory", type=Path, help="parent directory for new sites")
    parser.add_argument("--crate", type=Path, default=Path(__file__).resolve().parents[1],
                        help="use an unpacked crate instead of this checkout")
    args = parser.parse_args()
    try:
        patch_russet(args.directory, args.crate)
    except FileExistsError as error:
        parser.error(f"{error.filename} already exists. Use a fresh test directory.")
