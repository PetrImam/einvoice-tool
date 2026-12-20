# Release checklist

This checklist is a gate, not a promise that the current project is ready for
a stable release. Do not publish version 1.0.0 until every required item has
an explicit result and the release scope is approved.

## Required before 1.0.0

- [ ] Approve the exact supported document/profile/rule scope in
      [validation-scope.md](validation-scope.md).
- [ ] Review all public API behavior and decide which APIs are stable.
- [ ] Complete a final independent review of XML parsing, arithmetic,
      profile detection, and error handling.
- [ ] Review dependency advisories and update dependencies where necessary.
- [x] Pin every third-party GitHub Action in every workflow, including the
      Pages deployment workflow, to a verified full commit SHA with a version
      comment; weekly Dependabot updates are enabled.
- [ ] Run stable and MSRV CI, Clippy, rustdoc, optimized release-CLI build
      and smoke tests, package verification, WASM compilation, KoSIT
      differential validation, and RustSec audit on the exact release commit.
- [ ] Verify the packaged crate contains only intended files and licenses on the exact release commit.
- [ ] Review README, usage guide, validation scope, and CHANGELOG for
      consistency with the shipped implementation.
- [ ] Decide whether to publish a library crate, CLI binaries, browser demo,
      or a clearly defined subset of these deliverables.
- [ ] Prepare release notes, version tag, checksums, and reproducible
      instructions for consumers.
- [ ] Confirm licensing and attribution for all shipped assets and fixtures.
- [ ] Record known limitations and the absence of full EN 16931/XRechnung/
      Peppol certification unless independently established.

## Completed release controls

- All third-party GitHub Actions in the CI, KoSIT, security-audit, and Pages
  workflows are pinned to verified immutable commit SHAs. Weekly Dependabot
  updates are enabled; every proposed pin update must be reviewed and CI rerun
  before merging.
- The current development-branch CI verifies the Cargo archive file and
  license boundary, tests the unpacked crate, and compiles a downstream
  consumer against the packaged public API. Repeat these checks on the exact
  release commit before treating the release gate as complete.

## Current release blockers

- The validator intentionally implements only a selected subset of the
  standards; broad rule coverage and complete external code-list validation
  remain incomplete.
- There has not been a formal independent security audit or certification.
- A release artifact and distribution strategy has not yet been selected.

## Release discipline

- Never create or move a release tag until the release commit has passed all
  required checks.
- Do not silently change validation semantics in a patch release.
- Document behavior changes and migration notes in CHANGELOG.
- Do not describe the product as a complete or certified standards validator
  unless that claim is supported by the applicable formal evidence.
