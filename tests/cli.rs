use std::{fs, io::Read, path::Path, process::Stdio};

use assert_cmd::Command;
use predicates::prelude::*;
use tempfile::TempDir;

fn project() -> TempDir {
    let dir = tempfile::Builder::new()
        .prefix("project")
        .tempdir()
        .unwrap();
    fs::write(
        dir.path().join("a.rs"),
        "// hi\n\nfn main() {}\nfn b() {}\n",
    )
    .unwrap();
    fs::write(dir.path().join("b.sh"), "echo hi\n").unwrap();
    fs::create_dir(dir.path().join("node_modules")).unwrap();
    fs::write(dir.path().join("node_modules/c.js"), "a()\n").unwrap();
    dir
}

fn dot(dir: &Path, args: &[&str]) -> assert_cmd::assert::Assert {
    Command::cargo_bin("dot")
        .unwrap()
        .current_dir(dir)
        .args(args)
        .assert()
}

fn stdout(assert: assert_cmd::assert::Assert) -> String {
    String::from_utf8(assert.success().get_output().stdout.clone()).unwrap()
}

#[test]
fn piped_output_is_a_plain_table() {
    let dir = project();
    let text = stdout(dot(dir.path(), &[]));
    assert!(!text.contains('\x1b'));
    let rows: Vec<Vec<&str>> = text
        .lines()
        .map(|line| line.split_whitespace().collect())
        .filter(|row: &Vec<_>| !row.is_empty())
        .collect();
    assert_eq!(
        rows,
        [
            vec![
                "Language", "%", "code", "files", "lines", "comments", "blanks"
            ],
            vec!["Rust", "66.7%", "2", "1", "4", "1", "1"],
            vec!["Shell", "33.3%", "1", "1", "1", "0", "0"],
            vec!["Total", "100.0%", "3", "2", "5", "1", "1"],
        ]
    );
}

#[test]
fn every_way_to_name_the_directory_agrees() {
    let dir = project();
    let bare = stdout(dot(dir.path(), &[]));
    assert_eq!(bare, stdout(dot(dir.path(), &["."])));
    let absolute = dir.path().to_str().unwrap();
    assert_eq!(bare, stdout(dot(Path::new("/"), &[absolute])));
}

#[test]
fn all_includes_excluded_directories() {
    let dir = project();
    let text = stdout(dot(dir.path(), &["--all"]));
    assert!(text.contains("JavaScript"), "{text}");
}

#[test]
fn missing_path_is_an_error() {
    let dir = project();
    dot(dir.path(), &["nope"])
        .code(1)
        .stdout("")
        .stderr("dot: nope: No such file or directory\n");
}

#[test]
fn empty_directory_has_no_code() {
    let dir = tempfile::tempdir().unwrap();
    dot(dir.path(), &[]).success().stdout("No code found\n");
}

#[cfg(unix)]
#[test]
fn unreadable_files_are_reported() {
    use std::os::unix::fs::PermissionsExt;
    let dir = project();
    fs::set_permissions(dir.path().join("b.sh"), fs::Permissions::from_mode(0o000)).unwrap();
    dot(dir.path(), &[])
        .success()
        .stderr(predicate::str::contains("1 file could not be read"));
}

#[test]
fn closed_pipe_is_not_a_panic() {
    let dir = tempfile::tempdir().unwrap();
    for (i, extension) in ["rs", "sh", "js", "py", "c"].iter().enumerate() {
        fs::write(dir.path().join(format!("{i}.{extension}")), "a\n").unwrap();
    }
    let mut child = std::process::Command::new(assert_cmd::cargo::cargo_bin("dot"))
        .arg(dir.path())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    // Close the reading end before the program can write.
    drop(child.stdout.take());
    let mut errors = String::new();
    child
        .stderr
        .take()
        .unwrap()
        .read_to_string(&mut errors)
        .unwrap();
    assert!(child.wait().unwrap().success());
    assert_eq!(errors, "");
}

fn json(text: &str) -> serde_json::Value {
    serde_json::from_str(text).unwrap()
}

fn expected_json() -> serde_json::Value {
    serde_json::json!({
        "total": { "files": 2, "lines": 5, "code": 3, "comments": 1, "blanks": 1 },
        "languages": [
            { "name": "Rust", "percent": 66.67, "files": 1, "lines": 4, "code": 2, "comments": 1, "blanks": 1 },
            { "name": "Shell", "percent": 33.33, "files": 1, "lines": 1, "code": 1, "comments": 0, "blanks": 0 },
        ],
        "unreadable": 0,
    })
}

#[test]
fn json_goes_to_stdout() {
    let dir = project();
    let text = stdout(dot(dir.path(), &["--json"]));
    assert_eq!(json(&text), expected_json());
    assert!(text.ends_with("}\n"));
}

#[test]
fn json_of_an_empty_directory_is_still_json() {
    let dir = tempfile::tempdir().unwrap();
    let report = json(&stdout(dot(dir.path(), &["--json"])));
    assert_eq!(report["total"]["code"], 0);
    assert_eq!(report["languages"], serde_json::json!([]));
}

#[test]
fn json_file_is_written_and_never_counts_itself() {
    let dir = project();
    let file = dir.path().join("report.json");
    // The second run finds the report of the first one.
    for _ in 0..2 {
        assert_eq!(stdout(dot(dir.path(), &["-o", "report.json"])), "");
        assert_eq!(json(&fs::read_to_string(&file).unwrap()), expected_json());
    }
}

#[test]
fn other_file_names_get_the_table_unless_json_is_asked_for() {
    let dir = project();
    let table = stdout(dot(dir.path(), &[]));
    let file = dir.path().join("report.txt");
    dot(dir.path(), &["--output", "report.txt"]).success();
    assert_eq!(fs::read_to_string(&file).unwrap(), table);
    dot(dir.path(), &["--json", "--output", "report.txt"]).success();
    assert_eq!(json(&fs::read_to_string(&file).unwrap()), expected_json());
}

#[test]
fn unwritable_output_is_an_error() {
    let dir = project();
    dot(dir.path(), &["-o", "missing/report.json"])
        .code(1)
        .stderr("dot: missing/report.json: No such file or directory\n");
}

/// Runs `dot` in a pseudo-terminal and returns the raw output. Types each key
/// once the text before it has appeared.
#[cfg(target_os = "macos")]
fn in_terminal(dir: &Path, steps: &[(&str, &str)]) -> String {
    use std::io::Write;
    let mut child = std::process::Command::new("script")
        .args(["-q", "/dev/null", "sh", "-c"])
        .arg("stty rows 30 cols 110; \"$0\"; stty -a")
        .arg(assert_cmd::cargo::cargo_bin("dot"))
        .current_dir(dir)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .unwrap();
    let mut stdin = child.stdin.take().unwrap();
    let mut stdout = child.stdout.take().unwrap();
    let mut output = Vec::new();
    let mut buffer = [0; 4096];
    for (text, key) in steps {
        while !String::from_utf8_lossy(&output).contains(text) {
            let read = stdout.read(&mut buffer).unwrap();
            assert!(read > 0, "ended before showing {text}");
            output.extend_from_slice(&buffer[..read]);
        }
        write!(stdin, "{key}").unwrap();
        stdin.flush().unwrap();
    }
    stdout.read_to_end(&mut output).unwrap();
    child.wait().unwrap();
    String::from_utf8_lossy(&output).into_owned()
}

#[cfg(target_os = "macos")]
#[test]
fn terminal_shows_the_interface_and_is_restored() {
    let dir = project();
    let output = in_terminal(dir.path(), &[("Rust", "\r"), ("a.rs", "q")]);
    assert!(output.contains("\x1b[?1049h"), "{output}");
    assert!(output.contains("a.rs"), "{output}");
    assert!(output.contains("\x1b[?1049l"), "{output}");
    assert!(output.contains("\x1b[?1000l"), "{output}");
    let settings = output.rsplit("speed").next().unwrap();
    assert!(
        settings.contains(" icanon") && settings.contains(" echo "),
        "{settings}"
    );
}

#[cfg(target_os = "macos")]
#[test]
fn json_does_not_open_the_interface_in_a_terminal() {
    let dir = project();
    let output = std::process::Command::new("script")
        .args(["-q", "/dev/null"])
        .arg(assert_cmd::cargo::cargo_bin("dot"))
        .arg("--json")
        .current_dir(dir.path())
        .stdin(Stdio::null())
        .output()
        .unwrap();
    let output = String::from_utf8_lossy(&output.stdout);
    assert!(output.contains("\"languages\""), "{output}");
    assert!(!output.contains("\x1b[?1049h"), "{output}");
}
