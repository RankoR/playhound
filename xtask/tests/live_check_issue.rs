//! Runs `.github/scripts/live-check-issue.sh` with a fake `gh`.

#![cfg(target_os = "linux")]

use std::{
    env, fs,
    path::{Path, PathBuf},
    process::{self, Command, Stdio},
    sync::atomic::{AtomicUsize, Ordering},
};

const SCRIPT: &str = concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../.github/scripts/live-check-issue.sh"
);
const RUN_URL: &str = "https://example.invalid/example/repo/actions/runs/42";
const BOT_ISSUE: &str = "7 github-actions[bot] false\n";
const MAX_BODY: usize = 65536;

/// Names each call, records its arguments and its input, and prints the file
/// `<name>.out` as the answer. Fails when `<name>.fail` exists.
const FAKE_GH: &str = r#"#!/usr/bin/env bash
set -euo pipefail
case "$*" in
  'api --method GET --paginate repos/{owner}/{repo}/issues '*) name=find ;;
  'api repos/{owner}/{repo}/issues/7 '*) name=read ;;
  'api --paginate repos/{owner}/{repo}/labels?'*) name=labels ;;
  'api --method POST repos/{owner}/{repo}/issues/8/assignees '*) name=assign ;;
  'label create '*) name=new-label ;;
  'issue create '*) name=create ;;
  'issue comment 7 '*) name=comment ;;
  'issue edit 7 '*) name=edit ;;
  'issue close 7 '*) name=close ;;
  *) echo "unexpected call: $*" >&2; exit 1 ;;
esac
number="$(find "${FAKE_GH_DIR}" -name '*.args' | wc -l)"
call="${FAKE_GH_DIR}/${number}.${name}"
printf '%s\0' "$@" > "${call}.args"
cat > "${call}.stdin"
if [[ -e "${FAKE_GH_DIR}/${name}.out" ]]; then cat "${FAKE_GH_DIR}/${name}.out"; fi
if [[ -e "${FAKE_GH_DIR}/${name}.fail" ]]; then echo "HTTP 502" >&2; exit 1; fi
"#;

struct Call {
    name: String,
    args: Vec<String>,
    stdin: String,
}

struct Outcome {
    success: bool,
    output: String,
    calls: Vec<Call>,
}

impl Outcome {
    fn names(&self) -> Vec<&str> {
        self.calls.iter().map(|call| call.name.as_str()).collect()
    }

    fn call(&self, name: &str) -> &Call {
        self.calls
            .iter()
            .find(|call| call.name == name)
            .unwrap_or_else(|| panic!("no call {name}: {:?}\n{}", self.names(), self.output))
    }
}

struct FakeGh {
    dir: PathBuf,
}

impl FakeGh {
    /// A repository without issues of the bot and without the label.
    fn new() -> Self {
        static NEXT: AtomicUsize = AtomicUsize::new(0);
        let dir = Path::new(env!("CARGO_TARGET_TMPDIR")).join(format!(
            "live-check-issue-{}-{}",
            process::id(),
            NEXT.fetch_add(1, Ordering::Relaxed)
        ));
        fs::create_dir_all(dir.join("bin")).unwrap();
        fs::write(dir.join("gh.sh"), FAKE_GH).unwrap();
        // Another process writes the program. If this one did, a test that
        // starts a process at the same moment could keep the file open for
        // writing, and Linux refuses to run such a file.
        let installed = Command::new("install")
            .args(["-m", "755"])
            .arg(dir.join("gh.sh"))
            .arg(dir.join("bin/gh"))
            .status()
            .unwrap();
        assert!(installed.success());

        Self { dir }
            .answer("labels", "bug\nnot-live-check\n")
            .answer("create", "https://example.invalid/example/repo/issues/8\n")
            .answer("assign", "example-owner\n")
    }

    /// The issue 7 of the bot is open and has this body.
    fn with_issue(body: &str) -> Self {
        Self::new().answer("find", BOT_ISSUE).answer("read", body)
    }

    fn answer(self, name: &str, text: &str) -> Self {
        fs::write(self.dir.join(format!("{name}.out")), text).unwrap();
        self
    }

    fn fail(self, name: &str) -> Self {
        fs::write(self.dir.join(format!("{name}.fail")), "").unwrap();
        self
    }

    fn run(&self, status: &str, report: Option<&str>) -> Outcome {
        let report_file = self.dir.join("a report.md");
        if let Some(report) = report {
            fs::write(&report_file, report).unwrap();
        }
        let path = env::var("PATH").unwrap();
        let output = Command::new(SCRIPT)
            .arg(status)
            .arg(&report_file)
            .current_dir(&self.dir)
            .env("PATH", format!("{}/bin:{path}", self.dir.display()))
            .env("FAKE_GH_DIR", &self.dir)
            .env("OWNER", "example-owner")
            .env("GITHUB_SERVER_URL", "https://example.invalid")
            .env("GITHUB_REPOSITORY", "example/repo")
            .env("GITHUB_RUN_ID", "42")
            .stdin(Stdio::null())
            .output()
            .unwrap();
        Outcome {
            success: output.status.success(),
            output: [output.stdout, output.stderr]
                .map(|bytes| String::from_utf8(bytes).unwrap())
                .concat(),
            calls: self.calls(),
        }
    }

    fn calls(&self) -> Vec<Call> {
        let mut calls: Vec<(usize, Call)> = fs::read_dir(&self.dir)
            .unwrap()
            .filter_map(|entry| {
                let file = entry.unwrap().file_name().into_string().unwrap();
                let call = file.strip_suffix(".args")?;
                let (number, name) = call.split_once('.')?;
                let args = fs::read_to_string(self.dir.join(&file)).unwrap();
                let call = Call {
                    name: name.to_owned(),
                    args: args.split_terminator('\0').map(str::to_owned).collect(),
                    stdin: fs::read_to_string(self.dir.join(format!("{call}.stdin"))).unwrap(),
                };
                Some((number.parse().unwrap(), call))
            })
            .collect();
        calls.sort_by_key(|(number, _)| *number);
        calls.into_iter().map(|(_, call)| call).collect()
    }
}

impl Drop for FakeGh {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.dir);
    }
}

fn report(keys: &str) -> String {
    format!("# Live check\n\nSome fields are missing.\n\n<!-- live-check: {keys} -->\n")
}

fn assert_body(body: &str, report: &str) {
    let (intro, rest) = body.split_once("\n\n").unwrap();
    assert!(intro.contains(RUN_URL), "{intro}");
    assert_eq!(rest, report.trim_end());
}

#[test]
fn opens_an_issue_for_a_new_break_and_assigns_it() {
    let report = report("apps.data_safety search.fallback");
    let outcome = FakeGh::new().run("2", Some(&report));

    assert!(outcome.success, "{}", outcome.output);
    assert_eq!(
        outcome.names(),
        ["find", "labels", "new-label", "create", "assign"]
    );
    assert_eq!(outcome.call("new-label").args[2], "live-check");
    let create = outcome.call("create");
    assert_eq!(
        create.args[2..],
        [
            "--title",
            "Live check: Google Play answers changed",
            "--label",
            "live-check",
            "--body-file",
            "-"
        ]
    );
    assert_body(&create.stdin, &report);
    let assign = &outcome.call("assign").args;
    assert!(assign.contains(&"assignees[]=example-owner".to_owned()));
    assert!(!outcome.output.contains("::"), "{}", outcome.output);
}

#[test]
fn asks_for_open_issues_with_the_label_and_the_oldest_first() {
    let outcome = FakeGh::new().run("0", Some(&report("")));

    let find = &outcome.call("find").args;
    for expected in [
        "state=open",
        "labels=live-check",
        "sort=created",
        "direction=asc",
    ] {
        assert!(find.contains(&expected.to_owned()), "{find:?}");
    }
}

#[test]
fn does_not_create_a_label_that_exists() {
    let outcome = FakeGh::new()
        .answer("labels", "bug\nLive-Check\n")
        .run("2", Some(&report("app.title")));

    assert!(outcome.success, "{}", outcome.output);
    assert_eq!(outcome.names(), ["find", "labels", "create", "assign"]);
}

#[test]
fn keeps_an_issue_that_cannot_be_assigned() {
    let refused = FakeGh::new()
        .answer("assign", "{\"message\":\"Validation Failed\"}")
        .fail("assign");
    let ignored = FakeGh::new().answer("assign", "");

    for gh in [refused, ignored] {
        let outcome = gh.run("2", Some(&report("app.title")));
        assert!(outcome.success, "{}", outcome.output);
        outcome.call("create");
        assert!(outcome.output.contains("::warning::"), "{}", outcome.output);
    }
}

#[test]
fn replaces_the_body_without_a_comment_when_the_keys_are_the_same() {
    let old = report("app.title search.fallback");
    let new = old.replace("Some fields", "Three fields");
    // GitHub can return the line ends of a browser.
    let outcome = FakeGh::with_issue(&old.replace('\n', "\r\n")).run("2", Some(&new));

    assert!(outcome.success, "{}", outcome.output);
    assert_eq!(outcome.names(), ["find", "read", "edit"]);
    assert_eq!(outcome.call("edit").args[3..], ["--body-file", "-"]);
    assert_body(&outcome.call("edit").stdin, &new);
}

#[test]
fn comments_which_keys_are_new_and_which_are_gone() {
    let new = report("app.title reviews.text search.fallback");
    let outcome =
        FakeGh::with_issue(&report("app.price app.title search.fallback")).run("2", Some(&new));

    assert!(outcome.success, "{}", outcome.output);
    // The comment comes first. If the second call fails, the next run still sees
    // the old keys.
    assert_eq!(outcome.names(), ["find", "read", "comment", "edit"]);
    let comment = &outcome.call("comment").stdin;
    assert!(comment.contains(RUN_URL), "{comment}");
    assert!(
        comment
            .ends_with("\n\nNew:\n\n- `reviews.text`\n\nNot confirmed this time:\n\n- `app.price`"),
        "{comment}"
    );
    assert_body(&outcome.call("edit").stdin, &new);
}

#[test]
fn a_comment_has_no_empty_list() {
    let one = report("app.title");
    let two = report("app.price app.title");

    let added = FakeGh::with_issue(&one).run("2", Some(&two));
    let comment = &added.call("comment").stdin;
    assert!(comment.ends_with("New:\n\n- `app.price`"), "{comment}");
    assert!(!comment.contains("Not confirmed"), "{comment}");

    let removed = FakeGh::with_issue(&two).run("2", Some(&one));
    let comment = &removed.call("comment").stdin;
    assert!(
        comment.ends_with("Not confirmed this time:\n\n- `app.price`"),
        "{comment}"
    );
    assert!(!comment.contains("New"), "{comment}");
}

#[test]
fn an_issue_without_keys_gets_them_again() {
    let new = report("app.title");
    let outcome = FakeGh::with_issue("Somebody replaced the text.\n").run("2", Some(&new));

    assert!(outcome.success, "{}", outcome.output);
    let comment = &outcome.call("comment").stdin;
    assert!(comment.ends_with("New:\n\n- `app.title`"), "{comment}");
    assert_body(&outcome.call("edit").stdin, &new);
}

#[test]
fn closes_the_issue_when_everything_works_again() {
    let outcome = FakeGh::with_issue(&report("app.title")).run("0", Some(&report("")));

    assert!(outcome.success, "{}", outcome.output);
    assert_eq!(outcome.names(), ["find", "close"]);
    let close = &outcome.call("close").args;
    assert_eq!(close[3], "--comment");
    assert!(close[4].contains(RUN_URL), "{close:?}");
}

#[test]
fn does_nothing_when_everything_works_and_no_issue_is_open() {
    let outcome = FakeGh::new().run("0", Some(&report("")));

    assert!(outcome.success, "{}", outcome.output);
    assert_eq!(outcome.names(), ["find"]);
}

#[test]
fn leaves_the_issue_alone_without_a_result() {
    for status in ["3", "1", "101", ""] {
        let outcome =
            FakeGh::with_issue(&report("app.title")).run(status, Some(&report("app.price")));
        assert!(outcome.success, "{status}: {}", outcome.output);
        assert!(outcome.calls.is_empty(), "{status}: {:?}", outcome.names());
    }
}

#[test]
fn leaves_the_issue_alone_without_a_report() {
    for status in ["0", "2", "3"] {
        for report in [None, Some("")] {
            let outcome = FakeGh::with_issue("").run(status, report);
            // A confirmed break must not end in a green job without an issue.
            assert_eq!(
                outcome.success,
                status != "2",
                "{status}: {}",
                outcome.output
            );
            assert!(outcome.calls.is_empty(), "{status}: {:?}", outcome.names());
        }
    }
}

#[test]
fn ignores_issues_of_others_and_pull_requests() {
    let others = "3 somebody false\n4 github-actions false\n5 github-actions[bot] true\n";

    let broken = FakeGh::new()
        .answer("find", others)
        .run("2", Some(&report("app.title")));
    assert!(broken.success, "{}", broken.output);
    broken.call("create");

    let fine = FakeGh::new()
        .answer("find", others)
        .run("0", Some(&report("")));
    assert!(fine.success, "{}", fine.output);
    assert_eq!(fine.names(), ["find"]);
}

#[test]
fn uses_the_oldest_issue_of_the_bot() {
    let outcome = FakeGh::new()
        .answer(
            "find",
            &format!("3 somebody false\n{BOT_ISSUE}9 github-actions[bot] false\n"),
        )
        .run("0", Some(&report("")));

    // The fake `gh` accepts only the number 7.
    assert!(outcome.success, "{}", outcome.output);
    assert_eq!(outcome.names(), ["find", "close"]);
}

#[test]
fn fails_when_gh_fails() {
    for name in ["find", "labels", "new-label", "create"] {
        let outcome = FakeGh::new()
            .fail(name)
            .run("2", Some(&report("app.title")));
        assert!(!outcome.success, "{name}");
        assert_eq!(outcome.names().last(), Some(&name));
    }
    for name in ["find", "read", "comment", "edit"] {
        let outcome = FakeGh::with_issue(&report("app.title"))
            .fail(name)
            .run("2", Some(&report("app.price")));
        assert!(!outcome.success, "{name}");
        assert_eq!(outcome.names().last(), Some(&name));
    }
    let outcome = FakeGh::with_issue(&report("app.title"))
        .fail("close")
        .run("0", Some(&report("")));
    assert!(!outcome.success);
}

#[test]
fn fails_when_a_report_about_a_break_has_no_keys() {
    for report in [
        report(""),
        "# Live check\n".to_owned(),
        report("app.title") + "One more line.\n",
        report("app.title `Key`"),
    ] {
        let outcome = FakeGh::new().run("2", Some(&report));
        assert!(!outcome.success, "{report}");
        assert!(outcome.output.contains("::error::"), "{}", outcome.output);
        assert_eq!(outcome.names(), ["find"]);
    }
}

#[test]
fn keeps_characters_that_are_special_in_a_shell() {
    let special = "$(touch gone) `touch gone` ${HOME} $1 \"a\" 'b' \\n %s * ? ~ ! & | ; > gone é";
    let report = format!("-n {special}\n\n{}", report("app.title"));
    let gh = FakeGh::with_issue("");
    let outcome = gh.run("2", Some(&report));

    assert!(outcome.success, "{}", outcome.output);
    assert_body(&outcome.call("edit").stdin, &report);
    assert!(!gh.dir.join("gone").exists());
}

#[test]
fn cuts_a_long_report_but_keeps_its_last_line() {
    let line = "| a row with a long text é |\n";
    let last = "<!-- live-check: app.title search.fallback -->";
    let long = format!("{}\n{last}\n", line.repeat(4000));
    let outcome = FakeGh::new().run("2", Some(&long));

    assert!(outcome.success, "{}", outcome.output);
    let body = &outcome.call("create").stdin;
    assert!(body.len() <= MAX_BODY, "{}", body.len());
    assert!(body.len() > MAX_BODY - 2 * line.len(), "{}", body.len());
    let (intro, rest) = body.split_once("\n\n").unwrap();
    assert!(intro.contains("too long"), "{intro}");
    let (rows, end) = rest.split_once("\n\n").unwrap();
    assert_eq!(end, last);
    assert!(rows.lines().all(|row| row == line.trim_end()));
}

#[test]
fn a_report_that_just_fits_is_not_cut() {
    let intro = {
        let outcome = FakeGh::new().run("2", Some(&report("app.title")));
        let body = &outcome.call("create").stdin;
        body.split_once("\n\n").unwrap().0.len()
    };
    let end = "\n<!-- live-check: app.title -->";
    let fits = "a".repeat(MAX_BODY - intro - 2 - end.len()) + end;
    let outcome = FakeGh::new().run("2", Some(&fits));
    assert_eq!(outcome.call("create").stdin.len(), MAX_BODY);
    assert_body(&outcome.call("create").stdin, &fits);

    let outcome = FakeGh::new().run("2", Some(&format!("a{fits}")));
    let body = &outcome.call("create").stdin;
    assert!(body.len() <= MAX_BODY, "{}", body.len());
    assert!(body.ends_with(end), "the last line is missing");
}
