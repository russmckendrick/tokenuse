# Unreleased

Changes that should be included in the next release go here. Keep this file current during normal development; move the relevant notes into `docs/releases/<version>.md` only when preparing a release.

## Added

- Claude Opus 5.6 and Sonnet 5.6 now have their own names and prices in Claude Code, GitHub Copilot and Grok Build. Opus 5.6 costs $4 input and $20 output per million tokens, with cache reads at $0.20. Sonnet 5.6 costs $2 and $10, with cache reads at $0.10.
- Model simulator includes Arena Coding results for Opus 5.6 and Sonnet 5.6.

## Changed

- Refreshed the bundled prices and model benchmarks on December 26, 2026.

## Fixed

- Opus 5.6 and Sonnet 5.6 calls imported before this update were charged at Opus 5 and Sonnet 5 rates and grouped under those names. The first launch after updating corrects the stored cost of every call that matches the old formula exactly and leaves the rest alone.

## Removed

No removals recorded yet.
