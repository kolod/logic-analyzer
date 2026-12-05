# Quickstart: validating the release workflow

Needs push access to the repository and `gh` signed in. Test tags use a version that is never released for real
(for example `0.0.1-test.1` set on the feature branch only); they and their releases are deleted afterwards.

## S1. Static checks

```text
cargo test -p la-app --test release_workflow
```

Expected: pass on Windows and Debian.

## S2. Trial run (user story 3)

```text
gh workflow run release.yml --ref 024-release-publishing -f publish=false
gh run watch
gh run download <run id>
```

Expected: `verify`, `checks`, `windows`, `debian` pass; no `publish` job; two artifacts, each the package and its
`.sha256`; `sha256sum -c *.sha256` passes; no tag and no release created. Record the time of each job.

## S3. Refusals (user story 2)

| Case | How | Expected |
|---|---|---|
| version mismatch | tag `v9.9.9-test.1` on a commit whose crate version differs | `verify` fails naming both versions; no release |
| not on `main` | a correct test tag on a branch commit | `verify` fails "not on main"; no release |
| `publish` on a branch | `gh workflow run release.yml --ref <branch> -f publish=true` | `verify` fails |
| a failing check | a trial run on a throw-away branch with a broken desktop entry or icon path | `debian` (or `windows`) fails; no publish |
| existing release | re-run the release of an already published test tag | `publish` fails "release exists"; files unchanged |
| replace | the same with `-f publish=true -f replace=true` on the tag | files replaced, notes unchanged |

## S4. A test release (user stories 1 and 4)

After merging (the tag must be on `main`), with the crate version temporarily a test pre-release — or, before merging,
on a fork whose `main` holds the branch:

```text
git tag v<version> <commit on main>
git push origin v<version>
```

Expected: within 30 minutes a release `v<version>` with four files; a suffixed version is marked pre-release and the
"latest" release does not change; the notes start with the commit; downloading each file and checking it with the README
commands passes on Windows and on Debian. Delete the test release and tag afterwards
(`gh release delete v<version> --yes --cleanup-tag`).

## Results to record

The time of each job and of the whole run, the Inno Setup source on the Windows image (R4), whether the start check
works on the hosted Windows runner (R4), the `changes` behaviour in the call (R3), the notes format (R7).

## Recorded results

- **S1**: 11 tests pass.
- **S2** (2026-12-05, trial run on PR #67): `verify`, `windows`, `debian` pass (4 s, 19.6 min, 6.2 min); two artifacts with
  the four files; `sha256sum -c` passes for both; no tag and no release created.
- **S3, S4**: not yet run. They need test tags pushed to the repository (and, for publishing, a commit on `main`), which is
  left for the maintainer, before or after the merge.
