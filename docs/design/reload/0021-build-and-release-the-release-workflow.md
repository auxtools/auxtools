# Release workflow setup, checks, and step order

`.github/workflows/release.yml` depends on repository and marketplace configuration outside the
repository:

- A `release` environment restricted to `master`.
- A Visual Studio Marketplace Trusted Publishing policy for publisher `sohpea`, scoped to repository
  `auxtools/auxtools`, workflow `release.yml`, and environment `release`.
- An Open VSX trusted publisher for extension `sohpea.auxtools` with the same repository, workflow,
  and environment.
- A deploy key with write access and permission to bypass the rulesets protecting `master` and `v*`
  tags, with its private key in the `release` environment's `RELEASE_DEPLOY_KEY` secret.

## Publishing and version updates

The VS Code Marketplace rejects versions with a prerelease suffix, so a release version must be
plain `MAJOR.MINOR.PATCH`. The Publish job installs `vsce` and `ovsx` before pushing the tag and
`master`, so an install failure stops the release before anything is pushed. It pushes the tag and
`master` atomically: if `master` moved since the run started, the push is rejected, neither the tag
nor `master` is pushed, and the release must be run again manually (retrying Publish cannot succeed
because its commits no longer fast-forward `master`). Otherwise, Publish is safe to retry and skips
what is already done (a pushed tag, an existing GitHub release, or an already published extension
version).

`ci/set-version.py` relies on workspace packages having no `source` line in `Cargo.lock` to update
only workspace crates that inherit the workspace version, and edits `package.json` with a regular
expression instead of rewriting the JSON to keep its formatting.

## Applies to

- `.github/workflows/release.yml`
- `ci/set-version.py`
