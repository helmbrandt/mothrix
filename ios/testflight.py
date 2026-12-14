# SPDX-License-Identifier: MPL-2.0
"""A build just uploaded to TestFlight, handed to the testers: its notes
("What to Test", the commits since the build before it), beta review
asked for, and once Apple approved it (minutes, mostly), the external
group named. Run by the ios workflow after the upload, on the Mac:

    python3 -I ios/testflight.py

with ASC_KEY_ID, ASC_ISSUER_ID, ASC_KEY_PATH (the .p8 file),
UPLOAD_STARTED (when the upload began, ISO 8601 with its offset: the
build is the newest one uploaded since; without it the newest one),
BUNDLE_ID and GROUP (the external group's name) in the environment.
The testers get no mail or push about the build (it is in their
TestFlight app all the same), unless NOTIFY_TESTERS is `true`.

Each build's notes end with the commit it was built from, which is how
the next build knows where its notes start. Before there is one (or when
that commit is not in this checkout's history), the notes start after the
last release tag.

Without UPLOAD_STARTED (the workflow's hand_out: no build was made, the
newest one is handed out again) the checkout is whatever the branch is
now, not what that build was made from. So notes that name their commit
stay as they are, and a build without any gets notes that name none: the
build after it then starts its own at the last build that does.

Only Python's own modules, `openssl` (LibreSSL on macOS) for the
token's signature and curl for the calls: nothing to install on the Mac.
"""

import base64
import json
import os
import re
import subprocess
import sys
import time
import unicodedata
from datetime import datetime
import urllib.parse

API = "https://api.appstoreconnect.apple.com/v1"
# What TestFlight takes as "What to Test".
MOST_NOTES = 3900
MARK = "Built from "


def b64url(data):
    return base64.urlsafe_b64encode(data).rstrip(b"=").decode()


def der_to_raw(der):
    """An ECDSA signature as openssl writes it (DER: a sequence of two
    integers) as JWT wants it (r and s, 32 bytes each)."""
    if der[0] != 0x30:
        raise ValueError("not a DER sequence")
    at = 2 if der[1] < 0x80 else 2 + (der[1] & 0x7F)
    parts = []
    for _ in range(2):
        if der[at] != 0x02:
            raise ValueError("not a DER integer")
        length = der[at + 1]
        value = der[at + 2 : at + 2 + length].lstrip(b"\0")
        if len(value) > 32:
            raise ValueError("integer too long")
        parts.append(value.rjust(32, b"\0"))
        at += 2 + length
    return parts[0] + parts[1]


def token(key_id, issuer, key_path, now=None):
    """App Store Connect's JWT (ES256), valid for 15 minutes."""
    now = int(now if now is not None else time.time())
    header = {"alg": "ES256", "kid": key_id, "typ": "JWT"}
    claims = {"iss": issuer, "iat": now, "exp": now + 15 * 60, "aud": "appstoreconnect-v1"}
    signed = b64url(json.dumps(header).encode()) + "." + b64url(json.dumps(claims).encode())
    der = subprocess.run(
        ["openssl", "dgst", "-sha256", "-sign", key_path],
        input=signed.encode(),
        capture_output=True,
        check=True,
    ).stdout
    return signed + "." + b64url(der_to_raw(der))


class Api:
    def __init__(self, key_id, issuer, key_path):
        self.key = (key_id, issuer, key_path)

    def call(self, method, path, body=None, ok_codes=()):
        """The answer's JSON (None for an empty one). An error status
        among `ok_codes` is returned as `{"status": code, "errors": ...}`;
        any other ends the run, saying what Apple said.

        Through curl: on the Mac Python's own connections to Apple time
        out (seen 2026-12-11) where curl's go through. What curl is told
        goes in on its standard input, so the token is in no command line.

        Only a GET is asked again after a timeout or a 5xx: a POST Apple
        took whose answer did not come would be made twice, and answered
        409 the second time."""
        url = path if path.startswith("https://") else API + path
        config = [
            f"url = {quoted(url)}",
            f"request = {quoted(method)}",
            f"header = {quoted('Authorization: Bearer ' + token(*self.key))}",
            "silent", "show-error",
            "connect-timeout = 20", "max-time = 90",
            *(["retry = 3"] if method == "GET" else []),
            f"write-out = {quoted(chr(10) + '%{http_code}')}",
        ]
        if body is not None:
            config.append(f"header = {quoted('Content-Type: application/json')}")
            # ASCII only (json.dumps's default), with no raw line breaks.
            config.append(f"data-binary = {quoted(json.dumps(body))}")
        done = subprocess.run(["curl", "--config", "-"], input="\n".join(config) + "\n",
                              capture_output=True, text=True)
        if done.returncode != 0:
            sys.exit(f"{method} {path}: curl failed: {done.stderr.strip()}")
        text, _, status = done.stdout.rpartition("\n")
        code = int(status) if status.isdigit() else 0
        if 200 <= code < 300:
            return json.loads(text) if text.strip() else None
        if code in ok_codes:
            try:
                return {"status": code, "errors": json.loads(text).get("errors", [])}
            except ValueError:
                return {"status": code, "errors": []}
        sys.exit(f"{method} {path}: {code} {text}")

    def get(self, path, **query):
        if query:
            path += "?" + urllib.parse.urlencode(query)
        return self.call("GET", path)


def quoted(value):
    """A value in curl's config file: in double quotes, with backslashes
    and quotes escaped, and a line break as \\n."""
    return '"' + value.replace("\\", "\\\\").replace('"', '\\"').replace("\n", "\\n") + '"'


def git(*args):
    return subprocess.run(["git", *args], capture_output=True, text=True).stdout.strip()


def changelog_section(version, text):
    """The CHANGELOG's section of `version` as plain text (TestFlight
    shows no Markdown): what was added, changed and fixed, without its
    heading and the words about the release's files before them."""
    found = re.search(
        r"^## \[?" + re.escape(version) + r"\]?[^\n]*\n(.*?)(?=^## |\Z)", text, re.S | re.M
    )
    if not found:
        return ""
    section = found.group(1)
    first = section.find("### ")
    if first >= 0:
        section = section[first:]
    section = re.sub(r"^### +", "", section, flags=re.M)
    return section.replace("**", "").replace("`", "").strip()


def taken(text):
    """`text` without what TestFlight refuses in "What to Test" (409,
    "contains invalid characters", seen for ✕ on 2026-12-14): symbols
    and emoji (Unicode's "other symbol", and all past the basic plane).
    A cross or a tick is the letter or word for it, the rest goes."""
    words = {"✕": "x", "✖": "x", "✗": "x", "✓": "ok", "✔": "ok"}
    out = []
    for c in text:
        if c in words:
            out.append(words[c])
        elif ord(c) > 0xFFFF or unicodedata.category(c) in ("So", "Cs", "Co", "Cn"):
            continue
        else:
            out.append(c)
    return "".join(out)


def notes(since, head, changelog, built=True):
    """What changed from `since` (a commit, or None: everything) to
    `head`: the subjects of the commits that touch the app (newest
    first); a release's own commit ("0.17.3") is its CHANGELOG section.
    Within what TestFlight takes, with the commit it was built from at
    the end (not when `head` is not known to be that commit: `built`)."""
    span = f"{since}..{head}" if since else head
    log = git("log", "--no-merges", "--format=%s", span, "--",
              "ios", "ui", "crates/mothrix-core", "crates/mothrix-ffi", "CHANGELOG.md",
              # How builds get to TestFlight is nothing to test.
              ":(exclude)ios/testflight.py")
    entries = []
    for subject in filter(None, log.splitlines()):
        if re.fullmatch(r"\d+\.\d+\.\d+", subject):
            # A release: its notes, where it has a section (a version
            # tagged and never released has none, and says nothing).
            section = taken(changelog_section(subject, changelog) or "")
            if section:
                entries.append(f"Release {subject}:\n{section}")
        else:
            entries.append("• " + taken(subject))
    end = "\n\n" + MARK + head[:12] if built else ""
    if not entries:
        return "Nothing changed for the app since the last build." + end
    kept = []
    for at, entry in enumerate(entries):
        left = len(entries) - at - 1
        more = f"\n\n… and {left} more" if left else ""
        if len("\n\n".join(kept + [entry])) + len(more) + len(end) > MOST_NOTES:
            more = f"\n\n… and {len(entries) - at} more"
            return "\n\n".join(kept) + more + end
        kept.append(entry)
    return "\n\n".join(kept) + end


def newest_since(builds, started):
    """The build uploaded last, if that was after `started`: the one this
    run uploaded. Not by its number: Xcode's export gives the build a
    number of its own (one past the highest App Store Connect has), not
    the CURRENT_PROJECT_VERSION it was archived with."""
    latest = None
    for build in builds:
        uploaded = build["attributes"].get("uploadedDate")
        if not uploaded:
            continue
        at = datetime.fromisoformat(uploaded)
        if at >= started and (latest is None or at > latest[0]):
            latest = (at, build)
    return latest[1] if latest else None


def show_newest(api, app):
    """The app's newest builds as App Store Connect lists them, for the
    log: what the hand-out looks among."""
    answer = api.get("/builds", **{
        "filter[app]": app, "sort": "-uploadedDate", "limit": "3", "include": "preReleaseVersion",
    })
    versions = {
        v["id"]: v["attributes"].get("version")
        for v in answer.get("included", []) if v.get("type") == "preReleaseVersions"
    }
    for build in answer["data"]:
        a = build["attributes"]
        pre = ((build.get("relationships") or {}).get("preReleaseVersion") or {}).get("data") or {}
        print(f"  newest: {versions.get(pre.get('id'), '?')} ({a.get('version')}), "
              f"uploaded {a.get('uploadedDate')}, {a.get('processingState')}", flush=True)
    if not answer["data"]:
        print("  newest: none listed", flush=True)


def version_line(head):
    """mothrix's version, which TestFlight does not show (App Store
    Connect sees 1.0): Cargo.toml's, and whether this is the release
    itself or later work on top of it."""
    try:
        with open("Cargo.toml", encoding="utf-8") as file:
            cargo = file.read()
    except OSError:
        return "mothrix"
    found = re.search(r'^\[workspace\.package\][^\[]*?^version *= *"([^"]+)"', cargo, re.S | re.M)
    if not found:
        return "mothrix"
    version = found.group(1)
    if git("rev-list", "-n", "1", f"v{version}") == head:
        return f"mothrix {version}"
    return f"mothrix {version} and later changes"


def built_from(text):
    found = re.search(MARK + r"([0-9a-f]{7,40})", text or "")
    return found.group(1) if found else None


def main():
    env = os.environ
    api = Api(env["ASC_KEY_ID"], env["ASC_ISSUER_ID"], env["ASC_KEY_PATH"])

    apps = api.get("/apps", **{"filter[bundleId]": env["BUNDLE_ID"]})["data"]
    if not apps:
        sys.exit(f"No app with the bundle id {env['BUNDLE_ID']}.")
    for one in apps:
        print(f"App: {one['attributes'].get('name')} ({one['attributes'].get('bundleId')}, {one['id']})", flush=True)
    apps = [one for one in apps if one["attributes"].get("bundleId") == env["BUNDLE_ID"]] or apps
    app = apps[0]["id"]

    # The upload is in; Apple shows the build a few minutes later and
    # processes it (up to half an hour, usually less).
    build = None
    # Without a time (handing out again by hand): the newest build.
    started = datetime.fromisoformat(env.get("UPLOAD_STARTED") or "1970-01-01T00:00:00+00:00")
    print(f"Looking for the build uploaded since {started.isoformat()}", flush=True)
    deadline = time.time() + 45 * 60
    polls = 0
    while time.time() < deadline:
        if polls % 10 == 0:
            show_newest(api, app)
        polls += 1
        # Not by its version either: the app's Info.plist said 1.0 for
        # a long time, whatever Cargo.toml said.
        found = newest_since(api.get("/builds", **{
            "filter[app]": app,
            "sort": "-uploadedDate",
            "limit": "5",
        })["data"], started)
        if found:
            state = found["attributes"].get("processingState")
            print(f"Build {found['attributes'].get('version')}: {state}", flush=True)
        else:
            state = None
            print("The build: not there yet", flush=True)
        if state == "VALID":
            build = found["id"]
            break
        if state in ("FAILED", "INVALID"):
            sys.exit(f"Apple did not take the build: {state}.")
        time.sleep(30)
    if build is None:
        sys.exit("The build was not processed within 45 minutes; hand it out in App Store Connect.")

    have = {l["attributes"]["locale"]: l for l in api.get(f"/builds/{build}/betaBuildLocalizations")["data"]}
    # This run built it: the checkout is the commit it was built from.
    built_now = bool(env.get("UPLOAD_STARTED"))
    if not built_now and any(built_from(l["attributes"].get("whatsNew")) for l in have.values()):
        # Handed out again: its notes are those of the run that built it.
        # This checkout's would name commits it was never built from.
        print("What to Test: kept as the build has it.", flush=True)
    else:
        write_notes(api, app, build, have, built_now)
    hand_out(api, app, build, env["GROUP"])


def write_notes(api, app, build, have, built_now):
    """The build's "What to Test", in each language the app's beta
    information has. `have`: the notes it has, by language. `built_now`:
    the checkout is the commit the build was made from, and the notes
    say so."""
    # Where the notes start: the commit the build before this one was
    # built from, else the last release.
    since = None
    earlier = api.get("/builds", **{"filter[app]": app, "sort": "-uploadedDate", "limit": "10"})["data"]
    for other in earlier:
        if other["id"] == build:
            continue
        said = api.get(f"/builds/{other['id']}/betaBuildLocalizations")["data"]
        sha = next(filter(None, (built_from(l["attributes"].get("whatsNew")) for l in said)), None)
        if sha:
            if git("cat-file", "-t", sha) == "commit":
                since = sha
            break
    if since is None:
        since = git("describe", "--tags", "--abbrev=0", "--match", "v*", "HEAD^") or None
    head = git("rev-parse", "HEAD")
    try:
        with open("CHANGELOG.md", encoding="utf-8") as file:
            changelog = file.read()
    except OSError:
        changelog = ""
    what_to_test = version_line(head) + "\n\n" + notes(since, head, changelog, built_now)
    print("What to Test:\n" + what_to_test, flush=True)

    # The notes, in each language the app's beta information has (one at
    # least).
    locales = [l["attributes"]["locale"] for l in api.get(f"/apps/{app}/betaAppLocalizations")["data"]]
    for locale in locales or ["en-US"]:
        if locale in have:
            api.call("PATCH", f"/betaBuildLocalizations/{have[locale]['id']}", {"data": {
                "type": "betaBuildLocalizations", "id": have[locale]["id"],
                "attributes": {"whatsNew": what_to_test},
            }})
        else:
            api.call("POST", "/betaBuildLocalizations", {"data": {
                "type": "betaBuildLocalizations",
                "attributes": {"locale": locale, "whatsNew": what_to_test},
                "relationships": {"build": {"data": {"type": "builds", "id": build}}},
            }})


def hand_out(api, app, build, name):
    """The build into beta review and, once approved, into the external
    group called `name`."""
    # The external group of that name (there is an internal one called
    # void too, which gets every build by itself and takes none by hand).
    groups = [
        group for group in api.get("/betaGroups", **{"filter[app]": app, "filter[name]": name})["data"]
        if not group["attributes"].get("isInternalGroup")
    ]
    if not groups:
        sys.exit(f"No external TestFlight group called {name}.")

    quiet(api, build)

    # External testers get a build only after Apple's beta review, and
    # until then App Store Connect will not put it into an external group
    # (it answers 404, "no resource of type builds"). So: review first.
    # A build submitted already, or approved, is told back as 422.
    answer = api.call("POST", "/betaAppReviewSubmissions", {"data": {
        "type": "betaAppReviewSubmissions",
        "relationships": {"build": {"data": {"type": "builds", "id": build}}},
    }}, ok_codes=(409, 422))
    if answer and answer.get("status"):
        print(f"Beta review not asked for ({answer['status']}): {apple_said(answer)}", flush=True)
    else:
        print("Submitted for beta review.", flush=True)

    # Approved: in minutes for a version Apple has seen, longer for a new
    # one. Past half an hour the run ends without the group; `hand_out`
    # (by hand, in the workflow) does that part later.
    deadline = time.time() + 30 * 60
    while True:
        state = ((api.get(f"/builds/{build}/buildBetaDetail").get("data") or {})
                 .get("attributes") or {}).get("externalBuildState")
        print(f"External testing: {state}", flush=True)
        if state in ("BETA_APPROVED", "READY_FOR_BETA_TESTING", "IN_BETA_TESTING"):
            break
        if state in ("BETA_REJECTED", "EXPIRED", "MISSING_EXPORT_COMPLIANCE", "PROCESSING_EXCEPTION"):
            sys.exit(f"Not for external testers: {state}.")
        if time.time() > deadline:
            sys.exit("Still in beta review after 30 minutes: run the workflow with hand_out once "
                     "Apple approved it, to add it to the group.")
        time.sleep(30)

    for group in groups:
        api.call("POST", f"/betaGroups/{group['id']}/relationships/builds",
                 {"data": [{"type": "builds", "id": build}]})
        print(f"Added to the group {group['attributes'].get('name')}.", flush=True)


def quiet(api, build):
    """No mail and no push to the testers about this build (TestFlight's
    "notify testers" of the build, on by itself): it is in their
    TestFlight app all the same. With NOTIFY_TESTERS=true in the
    environment they are told as Apple does. Said before the build is
    handed out; a refusal does not keep it from the testers."""
    if os.environ.get("NOTIFY_TESTERS", "").lower() == "true":
        return
    detail = (api.get(f"/builds/{build}/buildBetaDetail").get("data") or {})
    if not detail.get("id"):
        print("Testers' notification: no beta detail to switch it off in.", flush=True)
        return
    if (detail.get("attributes") or {}).get("autoNotifyEnabled") is False:
        print("Testers are not notified of this build.", flush=True)
        return
    answer = api.call("PATCH", f"/buildBetaDetails/{detail['id']}", {"data": {
        "type": "buildBetaDetails", "id": detail["id"],
        "attributes": {"autoNotifyEnabled": False},
    }}, ok_codes=(403, 404, 409, 422))
    if answer and answer.get("status"):
        print(f"Testers' notification stays on ({answer['status']}): {apple_said(answer)}", flush=True)
    else:
        print("Testers are not notified of this build.", flush=True)


def apple_said(answer):
    return "; ".join(e.get("detail") or e.get("title", "") for e in answer.get("errors", []))


if __name__ == "__main__":
    main()
