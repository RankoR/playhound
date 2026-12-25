# Changelog

All notable changes are documented here. This project follows Semantic Versioning.

## [Unreleased]

## [0.2.0] - 2026-12-25

- **Breaking:** upgrade `jiff` from 0.2 to 1.x. The public timestamp fields on
  the models now use `jiff` 1.x `Timestamp`, so code that names or passes these
  values must also depend on `jiff` 1.x.
- Upgrade `scraper` to 0.29 and refresh the locked dependencies, resolving all
  RustSec advisories reported against the previous lockfile.
- Discover current storefront search results across ordered page sections so
  featured content preceding the result list does not break parsing.
- Add tag-triggered crates.io Trusted Publishing with OIDC authentication,
  release validation, and idempotent package checksum verification.

## [0.1.0] - 2026-07-18

- Initial async-first Rust library.
- Application details, search pagination and price filters, collections and age
  filters, review pagination and sorting, and search suggestions.
- Optional native blocking client.
- Explicit and environment proxy support, bounded responses, throttling, optional
  retries, strict TLS defaults, typed errors, structured tracing, and JSON output.
- Companion CLI with one command per operation and `check-all`.
- Compatibility with the current `/store/search` response and its server-side result
  cap, while retaining legacy continuation parsing for compatible responses.
