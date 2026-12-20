"""Read GitHub release inventory or download one asset by immutable ID."""
import argparse
import hashlib
import json
import os
import re
import subprocess
from pathlib import Path

REPO = "psykadel/rhodium"
BASE = "repos/" + REPO
TAG = re.compile(r"v(0|[1-9]\d*)\.(0|[1-9]\d*)\.(0|[1-9]\d*)", re.ASCII)
PKG = {"macOS": "macOS-Universal.dmg", "Windows": "Windows-x64.zip"}
API = ["gh", "api", "--hostname", "github.com", "--method", "GET"]


def get(path, pages=False):
    cmd = [*API, path]
    if pages:
        cmd.extend(["--paginate", "--slurp"])
    content = json.loads(subprocess.check_output(cmd))
    return [x for page in content for x in page] if pages else content


def inventory():
    user = get("user")["login"]
    repo = get(BASE)
    if (repo["full_name"].casefold() != REPO or repo["default_branch"] != "main"
            or repo["archived"] or repo["disabled"] or not repo["permissions"]["push"]):
        raise SystemExit("Repository, branch or access mismatch")
    releases = get(BASE + "/releases?per_page=100", True)
    stable = []
    rows = []
    for r in releases:
        tag = r["tag_name"]
        v = TAG.fullmatch(tag)
        public = not r["draft"] and not r["prerelease"] and bool(r["published_at"])
        assets = get(BASE + f'/releases/{r["id"]}/assets?per_page=100', True)
        platforms = [platform for platform, suffix in PKG.items()
                     if any(a["name"] == f"Rhodium-{tag}-{suffix}" and a["state"] == "uploaded"
                            for a in assets)]
        if v and public:
            stable.append((tuple(map(int, v.groups())), tag, platforms))
        row = {k: r.get(k) for k in ("id", "tag_name", "draft", "prerelease", "target_commitish",
                                      "published_at", "immutable", "html_url", "updated_at")}
        row["assets"] = [{k: a.get(k) for k in ("id", "name", "state", "size", "digest")}
                         for a in assets]
        rows.append(row)
    stable.sort(reverse=True)
    prior = {p: next((tag for _, tag, found in stable if p in found), None) for p in PKG}
    print(json.dumps(dict(repository_id=repo["id"], user=user, platform_baselines=prior,
                          highest=stable[0][1] if stable else None, releases=rows), indent=2))


def download(args):
    dest = args.file
    if not re.fullmatch("[a-fA-F0-9]{64}", args.sha256):
        raise SystemExit("An independent SHA-256 is required")
    want = args.sha256.lower()
    path = BASE + f"/releases/assets/{args.id}"
    metadata = get(path)
    if (metadata["id"] != args.id or metadata["state"] != "uploaded"
            or metadata["name"] != dest.name or metadata["size"] <= 0):
        raise SystemExit("Asset name, ID, state or size mismatch")
    if metadata.get("digest") and metadata["digest"].lower() != "sha256:" + want:
        raise SystemExit("GitHub digest conflicts with the original")
    dest.parent.mkdir(mode=0o700, exist_ok=True, parents=True)
    tmp = dest.with_name(dest.name + ".partial")
    if os.path.lexists(dest):
        raise SystemExit("Use a fresh destination for each download")
    with tmp.open("xb") as output:
        subprocess.run([*API, "-H", "Accept: application/octet-stream", path],
                       stdout=output, check=True)
    digest = hashlib.sha256()
    with tmp.open("rb") as data:
        for chunk in iter(lambda: data.read(1024 * 1024), b""):
            digest.update(chunk)
    if tmp.stat().st_size != metadata["size"] or digest.hexdigest() != want:
        raise SystemExit("Download failed size or SHA-256 verification")
    tmp.rename(dest)
    print(want, dest.name)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    commands = parser.add_subparsers(dest="action", required=True)
    commands.add_parser("inventory")
    asset = commands.add_parser("download")
    asset.add_argument("id", type=int)
    asset.add_argument("sha256")
    asset.add_argument("file", type=Path)
    args = parser.parse_args()
    if args.action == "inventory":
        inventory()
    else:
        download(args)
