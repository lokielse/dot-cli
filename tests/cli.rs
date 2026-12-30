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

/// Runs `dot` in a pseudo-terminal, types `input` and returns the raw output.
#[cfg(target_os = "macos")]
fn in_terminal(dir: &Path, input: &str) -> String {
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
    for key in input.chars() {
        std::thread::sleep(std::time::Duration::from_millis(300));
        write!(stdin, "{key}").unwrap();
        stdin.flush().unwrap();
    }
    let mut output = Vec::new();
    child
        .stdout
        .take()
        .unwrap()
        .read_to_end(&mut output)
        .unwrap();
    child.wait().unwrap();
    String::from_utf8_lossy(&output).into_owned()
}

#[cfg(target_os = "macos")]
#[test]
fn terminal_shows_the_interface_and_is_restored() {
    let dir = project();
    let output = in_terminal(dir.path(), "\rq");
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
