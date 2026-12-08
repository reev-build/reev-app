#!/usr/bin/env python3
"""Print what changed in a job's failure set since the previous comparable run.

A stable count is background. A count that moved is a signal, and a table of
forty-two names is read as background no matter how red it is. Two failures sat
unread for hours that way: a golden that went red when a status pill was added to
a running row, and an analyze failure that meant the cheap Dart lane could not
return a verdict on any tree at all. Both were printed on every run. What nobody
printed was the one sentence that matters - this one is new.

So this compares the failing names against the previous run of the same workflow
on the same branch and prints NEW RED, CLEARED and STILL RED by name.

When there is no comparable previous run it says so in words and stops. Printing
zero new failures because the baseline was missing is the same silent-success
shape this gate keeps finding elsewhere: a run that executed nothing is not a
green run, and a run with nothing to compare against is not a clean one.

"Not comparable" covers: no earlier completed run on the branch, its failure set
was not kept or has expired, or it did not reach the suites - it executed zero
tests, or it asked for fewer packages than this run did. It also covers an
artifact this tool could not download, and that case is printed as what it is:
the tool is broken, not the branch quiet. A run that ran half the
suite cannot tell you what is new in the other half.

Exit status is always 0. This reports; it does not gate. A reporter that fails a
job turns a missing baseline into a red that someone has to triage as if it were
code, and then the reporter gets removed.
"""

import argparse
import http.client
import io
import json
import os
import sys
import time
import urllib.error
import urllib.parse
import urllib.request
import zipfile


API = "https://api.github.com"


class _StripTokenOnCrossHostRedirect(urllib.request.HTTPRedirectHandler):
    """Follow the artifact redirect without carrying the token to the blob host.

    The artifact zip endpoint answers 302 to a signed URL on
    productionresultssa3.blob.core.windows.net. urllib's redirect handler copies
    every header from the original request onto the new one except
    content-length and content-type, so the GitHub token travelled to that host,
    and the blob service rejected it with 401 "Server failed to authenticate the
    request". previous_sets read that 401 as a rejected credential and reported
    every earlier run as having no usable artifact: run 48058219520 printed "NO
    COMPARABLE PREVIOUS RUN" against ten runs whose failure-set-packages
    artifacts were all present and unexpired until 2027-03-08.

    The signed URL carries its own authorization, so the token is removed
    whenever the redirect leaves the API host. Same-host redirects keep it.
    """

    def redirect_request(self, req, fp, code, msg, headers, newurl):
        new = super().redirect_request(req, fp, code, msg, headers, newurl)
        if new is None:
            return None
        if urllib.parse.urlsplit(newurl).netloc != urllib.parse.urlsplit(req.full_url).netloc:
            new.remove_header("Authorization")
        return new


_OPENER = urllib.request.build_opener(_StripTokenOnCrossHostRedirect())


def _get(url, token, raw=False):
    req = urllib.request.Request(url)
    req.add_header("Authorization", "Bearer %s" % token)
    req.add_header("Accept", "application/vnd.github+json")
    with _OPENER.open(req, timeout=60) as r:
        data = r.read()
    if raw:
        return data
    return json.loads(data.decode("utf-8"))


# The connection failed, as opposed to the request being answered badly. A
# dropped connection is a ConnectionResetError (http.client.RemoteDisconnected is
# one, and also a BadStatusLine), a reset or abort is a ConnectionError, and a
# stalled read is a TimeoutError; urllib wraps the same family in URLError.
_TRANSIENT = (ConnectionError, TimeoutError, http.client.HTTPException)


def _is_transient(e):
    """True when the connection failed, False when the server answered.

    An HTTPError is deliberately not transient. The server answered, so a 401 or a
    403 means the token is broken or expired, and that is the one failure that has
    to stay loud: retrying it four times and then printing "previous sets
    unavailable" would keep the job green while every future delta quietly
    disappeared. A dropped connection is worth a retry and worth degrading, a
    rejected credential is not.
    """
    if isinstance(e, urllib.error.HTTPError):
        return False
    if isinstance(e, urllib.error.URLError):
        return isinstance(e.reason, _TRANSIENT)
    return isinstance(e, _TRANSIENT)


def _get_retry(url, token, raw=False, attempts=4):
    """GET, retrying a dropped connection a few times with a short backoff.

    The API closes a connection now and then, and an unhandled one here reddened
    a job whose 1282 tests had all passed: run 47992910394 at 05:25:06Z died in
    previous_sets on http.client.RemoteDisconnected, not on anything the tree
    did. A delta is a convenience over the suite's own totals, so a connection
    that keeps dropping is raised to the caller, which says the comparison is
    unavailable and exits 0. It never becomes a red.

    An answered request that failed is not retried and not degraded: it is raised
    on the first attempt, because a wrong token must redden the step.
    """
    delay = 1.0
    last = None
    for attempt in range(attempts):
        try:
            return _get(url, token, raw=raw)
        except OSError as e:
            if not _is_transient(e):
                raise
            last = e
            if attempt + 1 < attempts:
                print("### github api dropped the connection (%s); retrying in %.0fs (%d of %d)"
                      % (type(e).__name__, delay, attempt + 1, attempts - 1), flush=True)
                time.sleep(delay)
                delay *= 2
    raise last


def parse_failure_set(text):
    """Split a failure-set file into its counts and its names.

    The counts are what decide whether two sets are comparable at all, so they
    live in the same file as the names: a names-only artifact cannot tell you
    that the run which produced it never reached the suites.
    """
    counts = {}
    names = []
    for line in text.splitlines():
        line = line.strip()
        if not line:
            continue
        if "=" in line and line.split("=", 1)[0] in ("executed", "packages", "unverified", "failed"):
            k, v = line.split("=", 1)
            try:
                counts[k] = int(v)
            except ValueError:
                counts[k] = None
        else:
            names.append(line)
    return counts, set(names)


def previous_sets(token, repo, workflow, branch, run_id, artifact, limit):
    """Yield (run, counts, names, why_not, kind) newest first, skipping this run.

    kind is None when the set was read, "no-baseline" when the run itself has
    nothing comparable to offer (no artifact, expired, never reached the suites),
    and "download" when the artifact exists but this tool failed to fetch it.
    The caller needs the difference: the first is a quiet branch, the second is a
    broken tool, and for ten runs they printed the same sentence.
    """
    url = "%s/repos/%s/actions/workflows/%s/runs?branch=%s&status=completed&per_page=%d" % (
        API, repo, workflow, branch, limit)
    runs = _get(url, token).get("workflow_runs", [])
    for run in runs:
        if str(run.get("id")) == str(run_id):
            continue
        rid = run.get("id")
        try:
            arts = _get_retry("%s/repos/%s/actions/runs/%s/artifacts" % (API, repo, rid), token)
        except urllib.error.HTTPError as e:
            # A 404 here says the API has no artifact list for that run at all,
            # which is a fact about the run, not a rejected credential: it takes
            # the same path as a run that uploaded nothing. Anything else is
            # raised, so a 401 stays loud.
            if e.code == 404:
                yield run, None, None, "the API has no artifacts for it (HTTP 404)", "no-baseline"
                continue
            raise
        hit = None
        for a in arts.get("artifacts", []):
            if a.get("name") == artifact:
                if a.get("expired"):
                    yield run, None, None, "its %s artifact has expired" % artifact, "no-baseline"
                    hit = "expired"
                else:
                    hit = a
                break
        if hit in (None, "expired"):
            if hit is None:
                yield run, None, None, "it uploaded no %s artifact" % artifact, "no-baseline"
            continue
        try:
            blob = _get("%s/repos/%s/actions/artifacts/%s/zip" % (API, repo, hit["id"]), token, raw=True)
        except urllib.error.HTTPError as e:
            yield run, None, None, "its %s artifact could not be downloaded (HTTP %s)" % (artifact, e.code), "download"
            continue
        text = None
        try:
            with zipfile.ZipFile(io.BytesIO(blob)) as z:
                for m in z.namelist():
                    if m.endswith("failure-set.txt"):
                        text = z.read(m).decode("utf-8", "replace")
                        break
        except zipfile.BadZipFile:
            yield run, None, None, "its %s artifact is not a zip" % artifact, "download"
            continue
        if text is None:
            yield run, None, None, "its %s artifact does not contain failure-set.txt" % artifact, "download"
            continue
        counts, names = parse_failure_set(text)
        yield run, counts, names, None, None


def comparable(cur, prev):
    """Return None when the two runs can be compared, else the reason they cannot."""
    if prev is None:
        return "the previous run has no failure set"
    if cur.get("packages") is not None and prev.get("packages") is not None:
        if prev["packages"] != cur["packages"]:
            return ("the previous run asked for %s packages and this one asked for %s"
                    % (prev["packages"], cur["packages"]))
    if not prev.get("executed"):
        return "the previous run executed no tests, so it has no failure set to compare"
    return None


def report(cur_counts, cur_names, prev_run, prev_counts, prev_names):
    new = sorted(cur_names - prev_names)
    cleared = sorted(prev_names - cur_names)
    still = sorted(cur_names & prev_names)
    sha = (prev_run.get("head_sha") or "")[:8]
    print("### failure delta against run %s at %s (%s)"
          % (prev_run.get("id"), sha, prev_run.get("head_branch")))
    print("### previous: executed=%s packages=%s failed=%s"
          % (prev_counts.get("executed"), prev_counts.get("packages"), prev_counts.get("failed")))
    print("### this run: executed=%s packages=%s failed=%s"
          % (cur_counts.get("executed"), cur_counts.get("packages"), cur_counts.get("failed")))
    if new:
        print("NEW RED (%d): %s" % (len(new), ", ".join(new)))
        # A warning annotation puts the new names in the run's own annotation
        # list, which is the only place on the run page that cannot be scrolled
        # past without reading.
        print("::warning title=NEW RED since %s::%s" % (sha, ", ".join(new)))
    else:
        print("NEW RED (0): nothing that was not already red on the previous run")
    if cleared:
        print("CLEARED (%d): %s" % (len(cleared), ", ".join(cleared)))
    else:
        print("CLEARED (0): nothing went green since the previous run")
    print("STILL RED (%d of %d): %s" % (len(still), len(cur_names), ", ".join(still) if still else "none"))


def print_no_baseline(branch, looked, kinds):
    """Say why there is no baseline in the head line itself.

    A branch with nothing comparable on it and a client that cannot fetch an
    artifact that is sitting there are opposite facts, and both used to print
    "every earlier run was unusable as a baseline". The second one hid inside
    that sentence for the whole life of this branch: the artifact download was
    sending the GitHub token to the blob host, every earlier run answered 401,
    and ten runs in a row reported a quiet branch that was not quiet. So the
    head line now names the class, and a failed download says out loud that the
    tool is the thing that is broken.
    """
    if not kinds:
        print("NO COMPARABLE PREVIOUS RUN on %s: there is no earlier completed run on this "
              "branch, so this run has nothing to be compared against." % branch)
        return
    downloads = kinds.count("download")
    if downloads:
        print("NO COMPARABLE PREVIOUS RUN on %s: %d of the %d earlier runs looked at could not "
              "be downloaded, so the baseline is missing because this tool failed to fetch it, "
              "not because the branch is quiet." % (branch, downloads, len(kinds)))
        print("That is a defect in this tool, not a reading of this run. Fix the fetch before "
              "treating any red here as new.")
    else:
        print("NO COMPARABLE PREVIOUS RUN on %s: none of the %d earlier runs looked at reached "
              "the suites with a comparable failure set, so the branch offers no baseline."
              % (branch, len(kinds)))
    for line in looked:
        print("  looked at %s" % line)
    print("So this run reports no delta at all. It is not a clean run and it is not a new red; "
          "it is a run with nothing to be compared against.")


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--artifact", required=True, help="artifact name carrying failure-set.txt")
    ap.add_argument("--file", required=True, help="this run's failure-set.txt")
    ap.add_argument("--previous-file", help="compare against a local file instead of the API (for testing)")
    ap.add_argument("--workflow", default=os.environ.get("GITHUB_WORKFLOW_REF", "").split("@")[0].split("/")[-1] or "linux-gates.yml")
    ap.add_argument("--limit", type=int, default=10, help="how many previous runs to look at")
    args = ap.parse_args()

    if not os.path.exists(args.file):
        print("NO FAILURE DELTA: this run wrote no failure set, so there is nothing to compare. "
              "That is a harness problem in the recording step, not a clean run.")
        return 0
    with open(args.file) as f:
        cur_counts, cur_names = parse_failure_set(f.read())
    print("### this run's failure set: %d name(s), executed=%s packages=%s"
          % (len(cur_names), cur_counts.get("executed"), cur_counts.get("packages")))

    if args.previous_file:
        with open(args.previous_file) as f:
            prev_counts, prev_names = parse_failure_set(f.read())
        reason = comparable(cur_counts, prev_counts)
        if reason:
            print("NO COMPARABLE PREVIOUS RUN: %s" % reason)
            return 0
        report(cur_counts, cur_names, {"id": "local", "head_sha": "local", "head_branch": "local"},
               prev_counts, prev_names)
        return 0

    token = os.environ.get("GITHUB_TOKEN")
    repo = os.environ.get("GITHUB_REPOSITORY")
    branch = os.environ.get("GITHUB_REF_NAME")
    run_id = os.environ.get("GITHUB_RUN_ID")
    if not (token and repo and branch and run_id):
        print("NO COMPARABLE PREVIOUS RUN: this step has no GITHUB_TOKEN/GITHUB_REPOSITORY/"
              "GITHUB_REF_NAME/GITHUB_RUN_ID, so it cannot look up the previous run.")
        return 0

    looked = []
    kinds = []
    try:
        for run, prev_counts, prev_names, why, kind in previous_sets(
                token, repo, args.workflow, branch, run_id, args.artifact, args.limit):
            if why:
                looked.append("run %s: %s" % (run.get("id"), why))
                kinds.append(kind or "no-baseline")
                continue
            reason = comparable(cur_counts, prev_counts)
            if reason:
                looked.append("run %s: %s" % (run.get("id"), reason))
                kinds.append("no-baseline")
                continue
            report(cur_counts, cur_names, run, prev_counts, prev_names)
            return 0
    except OSError as e:
        if not _is_transient(e):
            raise
        # A connection the API will not hold open is not a result. The delta is a
        # convenience laid over the suite's own totals, so an unfetchable
        # baseline says so in words and stops; it does not fail the job, because
        # a reporter that can redden a run gets removed and then the new-red
        # sentence is gone for good. A request the server answered and refused
        # (HTTPError) is re-raised above instead: a broken token must redden the
        # step rather than turn every future delta into a silent "unavailable".
        print("PREVIOUS SETS UNAVAILABLE: the GitHub API closed the connection (%s: %s)."
              % (type(e).__name__, e))
        print("This run's own failure set stands on its own: %d name(s), executed=%s packages=%s."
              % (len(cur_names), cur_counts.get("executed"), cur_counts.get("packages")))
        print("No delta is reported against an earlier run. That is a gap in the comparison, "
              "not a red in this run.")
        return 0

    print_no_baseline(branch, looked, kinds)
    return 0


if __name__ == "__main__":
    sys.exit(main())
