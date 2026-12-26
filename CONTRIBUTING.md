# Contributing

Thank you for helping improve PlayHound.

## Development

The minimum supported Rust version is 1.88. Use a current stable toolchain for
normal development.

```text
cargo fmt --all -- --check
cargo clippy --workspace --all-targets --all-features -- -D warnings
cargo test --workspace --all-features
cargo test --no-default-features --lib
cargo doc --all-features --no-deps
```

Tests must be deterministic and must never contact Google Play or any other
network service. Use the fake transport and sanitized fixtures. Every test must
live in a separate file under `tests/`; production source files may only attach
those files with `#[path = ...] mod tests`.

Never commit real application IDs, application or developer names, user names,
emails, image URLs, review IDs, continuation tokens, or raw captured pages.
Fixture data uses `com.example.*`, `example.invalid`, and generic display text.

Keep parsing, wire construction, transport, models, clients, and CLI behavior in
separate modules. Public API changes need documentation, black-box tests, and a
changelog entry.

## Live check

The workflow `live-check.yml` asks Google Play once a day whether PlayHound still
reads its answers correctly. You can run the same check by hand:

```text
cargo run --release -p playhound-xtask -- live-check report.md
```

It pauses between requests, so a run takes about 20 minutes. It repeats what
failed after a longer pause and can then take more than two hours. Checks of
single applications take others then; those that judge a whole chart repeat it.
Only the same problem in two rounds is a confirmed break. A check that passes in
the last round has passed, even after two rounds with the same problem, and an
open issue is closed then. A break that comes back is found the next day. A call
that never gets an answer is a break too, but only when Google still answers
other calls. The check is not a test and must not become one: tests never contact
the network. Offline tests of the checks ask the store in
`xtask/tests/support/google.rs` instead.

The check asks for every operation, but not for every option. For example, it
does not ask for the chart of new paid applications, for most filters of reviews,
or for the store pages of watches and cars.

It takes its applications from the charts of the day and judges how many of them
have a field, so one odd application changes nothing. The rules are in
`xtask/src/live/rules.rs`. A new field of a result model needs a rule there, or
an entry with a reason in the list of unchecked fields. A second list there names
the fields that the library fills from more than one place: the check cannot see
when only one of these places moves.

The exit status is the result. A run on GitHub is green only for `0`:

- `0`: everything works.
- `2`: a break is confirmed. The report names it.
- `3`: a part of the check has no result, mostly because Google refused the
  client or was unreachable. No break is confirmed, but nothing is proven either.
  One such run needs no action; many in a row do.
- Anything else: the check itself failed. This says nothing about Google Play.

A confirmed break opens one issue with the label `live-check`, assigned to the
owner of the repository. GitHub also sends its notification about a scheduled run
to the user who last changed the `cron` line, or who last enabled the workflow
again, if that user has notifications for GitHub Actions turned on.

Fix the cause and leave the issue open. Each run with a result updates it,
comments when the list of breaks changes, and closes it when everything works
again. Do not remove the label: without it, the next run opens a second issue. A
run by hand on another branch shows its result, but does not touch the issue.

GitHub disables the schedule of a public repository after 60 days without
activity in the repository. To enable it again, open "Actions", select "Live
check", and click "Enable workflow", or run `gh workflow enable live-check.yml`.

## Pull requests

Keep changes focused. Explain user-visible behavior, tests, and any expected
upstream response-shape assumptions. By contributing, you agree that your
contribution is licensed under Apache-2.0.
