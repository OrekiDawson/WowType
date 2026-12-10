"""Enforce the Fork's Dependabot queue and merge reviewed lockfile patches."""
import json
import os
from pathlib import Path
import re
import subprocess
import sys
import tomllib
from urllib.request import Request, urlopen

REPO = "OrekiDawson/WowType"
UPSTREAM = "Gloridust/WowType"
BOT_ID = 49699333
GITHUB_WEB_FLOW_ID = 19864447
ROUTINE = re.compile(r"dependabot/(?:[^/]+/)*routine-(?:cargo|tooling)(?:-[0-9a-f]+)?")
PATCH = re.compile(r"([1-9]\d*)\.(\d+)\.(\d+)")
REGISTRY = "registry+https://github.com/rust-lang/crates.io-index"
REQUIRED = {
    "Kody Code Review": 413034,
    "Socket Security: Pull Request Alerts": 156372,
    "Socket Security: Project Report": 156372,
}


def api(endpoint, *options):
    output = subprocess.check_output(["gh", "api", endpoint, *options], timeout=35)
    return json.loads(output) if output.strip() else None


def pages(endpoint):
    return [item for page in api(endpoint, "--paginate", "--slurp") for item in page]


def open_pulls(repo):
    return pages(f"repos/{repo}/pulls?state=open&per_page=100")


def routine(pull):
    head_repo = pull["head"]["repo"]
    return (
        pull["user"]["id"] == BOT_ID
        and pull["user"]["type"] == "Bot"
        and pull["base"]["ref"] == "main"
        and head_repo is not None
        and head_repo["id"] == pull["base"]["repo"]["id"]
        and ROUTINE.fullmatch(pull["head"]["ref"]) is not None
    )


def verified(pull):
    number = pull["number"]
    head = pull["head"]["sha"]
    commits = pages(f"repos/{REPO}/pulls/{number}/commits?per_page=100")
    if not commits or len(commits) != pull["commits"] or commits[-1]["sha"] != head:
        return False
    return all(
        (commit["author"] or {}).get("id") == BOT_ID
        and (commit["committer"] or {}).get("id") in {BOT_ID, GITHUB_WEB_FLOW_ID}
        and commit["commit"]["verification"]["verified"] is True
        for commit in commits
    )


def reconcile():
    forks = open_pulls(REPO)
    upstream = sum(pull["user"]["login"] == "OrekiDawson" for pull in open_pulls(UPSTREAM))
    version_updates = sorted(
        (pull for pull in forks if routine(pull)), key=lambda pull: pull["number"]
    )
    available = max(0, min(2, 5 - upstream - (len(forks) - len(version_updates))))
    for pull in version_updates[available:]:
        number = pull["number"]
        current = api(f"repos/{REPO}/pulls/{number}")
        if (
            current["state"] == "open"
            and current["head"]["sha"] == pull["head"]["sha"]
            and routine(current)
            and verified(current)
        ):
            api(f"repos/{REPO}/pulls/{number}", "--method", "PATCH", "-f", "state=closed")
            print(f"Deferred routine Dependabot PR #{number}: no project PR slot.")


def cargo_patch(before, after):
    old, new = tomllib.loads(before), tomllib.loads(after)
    old_packages = old.pop("package")
    new_packages = new.pop("package")
    old_crate = [row for row in old_packages if row["name"] == "anyhow"]
    new_crate = [row for row in new_packages if row["name"] == "anyhow"]
    if old != new or len(old_crate) != 1 or len(new_crate) != 1:
        return None
    if [row for row in old_packages if row not in old_crate] != [
        row for row in new_packages if row not in new_crate
    ]:
        return None
    old_entry, new_entry = old_crate[0], new_crate[0]
    old_version, new_version = (PATCH.fullmatch(row["version"]) for row in (old_entry, new_entry))
    if not old_version or not new_version or old_version.groups()[:2] != new_version.groups()[:2]:
        return None
    if int(new_version[3]) <= int(old_version[3]) or old_entry.get("source") != REGISTRY:
        return None
    updates = {"version", "checksum"}
    if {k: v for k, v in old_entry.items() if k not in updates} != {
        k: v for k, v in new_entry.items() if k not in updates
    }:
        return None
    if re.fullmatch(r"[a-f0-9]{64}", new_entry.get("checksum", "")):
        return old_entry, new_entry
    return None


def lockfile(sha):
    return subprocess.check_output(
        ["gh", "api", f"repos/{REPO}/contents/Cargo.lock?ref={sha}",
         "-H", "Accept: application/vnd.github.raw+json"],
        timeout=35, text=True, encoding="utf-8",
    )


def registry_version(entry):
    url = f"https://crates.io/api/v1/crates/anyhow/{entry['version']}"
    request = Request(url, headers={"User-Agent": "OrekiDawson/WowType dependency maintenance"})
    with urlopen(request, timeout=20) as response:
        data = json.load(response)["version"]
    if (
        data["crate"] != "anyhow"
        or data["num"] != entry["version"]
        or data["checksum"] != entry["checksum"]
        or data["yanked"]
    ):
        return None
    return data.get("license")


def has_checks(sha):
    checks = api(f"repos/{REPO}/commits/{sha}/check-runs?filter=latest&per_page=100")
    if checks["total_count"] > 100:
        return False
    for name, app_id in REQUIRED.items():
        matching = [check for check in checks["check_runs"] if check["name"] == name]
        if len(matching) != 1 or matching[0]["conclusion"] != "success":
            return False
        if matching[0]["app"]["id"] != app_id:
            return False
    return True


def has_license_evidence(pull, base, sha):
    if pull["changed_files"] != 1 or not verified(pull):
        return False
    files = api(f"repos/{REPO}/pulls/{pull['number']}/files")
    if [(file["filename"], file["status"]) for file in files] != [("Cargo.lock", "modified")]:
        return False
    comparison = api(f"repos/{REPO}/compare/{base}...{sha}")
    if (
        comparison["status"] != "ahead"
        or comparison["merge_base_commit"]["sha"] != base
        or [(file["filename"], file["status"]) for file in comparison["files"]]
        != [("Cargo.lock", "modified")]
    ):
        return False
    change = cargo_patch(lockfile(base), lockfile(sha))
    if not change:
        return False
    previous, current = map(registry_version, change)
    if previous != current or current not in {"MIT OR Apache-2.0", "Apache-2.0 OR MIT"}:
        return False
    print(f"HEAD {sha}: verified Dependabot Cargo.lock patch, unchanged registry license ({current}).")
    return True


def merge_reviewed_patch(sha):
    if not re.fullmatch(r"[a-f0-9]{40}", sha):
        return
    main = api(f"repos/{REPO}/git/ref/heads/main")["object"]["sha"]
    if not has_checks(sha):
        return
    for pull in open_pulls(REPO):
        if not routine(pull) or pull["draft"] or pull["head"]["sha"] != sha:
            continue
        number = pull["number"]
        pull = api(f"repos/{REPO}/pulls/{number}")
        if pull["state"] != "open" or pull["draft"] or not routine(pull) or pull["head"]["sha"] != sha:
            return
        # Run the same full CI used for product changes. Do not accept a push
        # run, a previous HEAD, or just a single similarly named check.
        runs = api(f"repos/{REPO}/actions/workflows/ci.yml/runs?"
                   f"event=pull_request&head_sha={sha}&per_page=10")["workflow_runs"]
        if (
            not runs
            or runs[0]["conclusion"] != "success"
            or runs[0]["head_branch"] != pull["head"]["ref"]
            or [item["number"] for item in runs[0]["pull_requests"]] != [number]
        ):
            return
        jobs = api(f"repos/{REPO}/actions/runs/{runs[0]['id']}/jobs?per_page=100")
        applicable = [job for job in jobs["jobs"] if job["name"] != "发布"]
        if (
            jobs["total_count"] > 100
            or not any(job["name"] == "Rust 核心测试" for job in applicable)
            or any(job["conclusion"] != "success" for job in applicable)
        ):
            return
        if not has_license_evidence(pull, main, sha):
            return
        if api(f"repos/{REPO}/git/ref/heads/main")["object"]["sha"] != main:
            return
        # GitHub enforces the real Ruleset, branch protection and exact HEAD.
        result = api(f"repos/{REPO}/pulls/{pull['number']}/merge",
                     "--method", "PUT", "-f", f"sha={sha}", "-f", "merge_method=squash")
        if not result["merged"]:
            raise RuntimeError(result["message"])
        print(f"Merged verified patch #{number}.")
        return


if __name__ == "__main__":
    if os.environ.get("GITHUB_REPOSITORY") != REPO:
        sys.exit("This policy only runs on the WowType Fork.")
    event = json.loads(Path(os.environ["GITHUB_EVENT_PATH"]).read_text())
    name = os.environ["GITHUB_EVENT_NAME"]
    if name == "pull_request_target":
        if sys.argv[1:] == ["license-evidence"]:
            requested = event["pull_request"]
            pull = api(f"repos/{REPO}/pulls/{requested['number']}")
            sha = pull["head"]["sha"]
            base = api(f"repos/{REPO}/git/ref/heads/main")["object"]["sha"]
            if not (routine(pull) and sha == requested["head"]["sha"] and has_license_evidence(pull, base, sha)):
                print("This update requires the normal license review.")
        else:
            reconcile()
    elif name == "workflow_run":
        run = event["workflow_run"]
        if run["event"] == "pull_request" and run["conclusion"] == "success":
            merge_reviewed_patch(run["head_sha"])
    elif name == "check_run":
        check = event["check_run"]
        if check["name"] in REQUIRED and check["conclusion"] == "success":
            merge_reviewed_patch(check["head_sha"])
