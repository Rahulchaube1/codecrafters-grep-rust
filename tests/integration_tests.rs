use std::fs;
use std::io::Write;
use std::process::{Command, Stdio};

use codecrafters_grep::regex::Regex;

fn run_grep_stdin(args: &[&str], stdin_data: &str) -> (String, i32) {
    let bin = env!("CARGO_BIN_EXE_codecrafters-grep");
    let mut child = Command::new(bin)
        .args(args)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("failed to spawn grep");
    child
        .stdin
        .as_mut()
        .unwrap()
        .write_all(stdin_data.as_bytes())
        .unwrap();
    let out = child.wait_with_output().unwrap();
    (
        String::from_utf8(out.stdout).unwrap(),
        out.status.code().unwrap_or(-1),
    )
}

#[test]
fn regex_base_quantifiers_alternation_and_backreferences() {
    assert!(Regex::compile(r"\d apple").unwrap().is_match("3 apples"));
    assert!(!Regex::compile(r"\d apple").unwrap().is_match("sally has 1 orange"));
    assert!(Regex::compile(r"[^abc]").unwrap().is_match("cabd"));
    assert!(!Regex::compile(r"[^abc]").unwrap().is_match("cab"));
    assert!(Regex::compile(r"^log").unwrap().is_match("log"));
    assert!(!Regex::compile(r"^log").unwrap().is_match("slog"));
    assert!(Regex::compile(r"dog$").unwrap().is_match("hotdog"));
    assert!(Regex::compile(r"ca+ts?").unwrap().is_match("caaat"));
    assert!(Regex::compile(r"d.g").unwrap().is_match("dog"));
    assert!(Regex::compile(r"a (cat|dog)").unwrap().is_match("a dog"));
    assert!(Regex::compile(r"\d{3}-\d{2,4}").unwrap().is_match("123-456"));

    // Single, multiple, and nested backreferences
    assert!(Regex::compile(r"(cat) and \1").unwrap().is_match("cat and cat"));
    assert!(!Regex::compile(r"(cat) and \1").unwrap().is_match("cat and dog"));
    assert!(Regex::compile(r"(\d+) (\w+) squares and \1 \2 circles")
        .unwrap()
        .is_match("3 red squares and 3 red circles"));
    assert!(Regex::compile(r"(([abc]+)-([def]+)) is \1, not ([^xyz]+), \2, \3")
        .unwrap()
        .is_match("abc-def is abc-def, not efg, abc, def"));
}

#[test]
fn cli_printing_only_matching_and_recursive_files() {
    let (out, code) = run_grep_stdin(&["-E", r"\d+"], "foo\nbar 123\nbaz 456\n");
    assert_eq!(code, 0);
    assert_eq!(out, "bar 123\nbaz 456\n");

    let (out_o, code_o) = run_grep_stdin(&["-o", "-E", r"\d+"], "a 12 b 345 c\n");
    assert_eq!(code_o, 0);
    assert_eq!(out_o, "12\n345\n");

    let dir = std::env::temp_dir().join(format!("cc_grep_test_{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(dir.join("sub")).unwrap();
    fs::write(dir.join("a.txt"), "apple\nbanana\n").unwrap();
    fs::write(dir.join("sub/b.txt"), "apricot\ncherry\n").unwrap();

    let bin = env!("CARGO_BIN_EXE_codecrafters-grep");
    let out = Command::new(bin)
        .args(["-r", "-E", "^ap", dir.to_str().unwrap()])
        .output()
        .unwrap();
    assert!(out.status.success());
    let stdout = String::from_utf8(out.stdout).unwrap();
    assert!(stdout.contains("a.txt:apple\n"));
    assert!(stdout.contains("b.txt:apricot\n"));

    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn color_highlighting_modes() {
    let (out, code) = run_grep_stdin(&["--color=always", "-E", r"\d"], "only1digit\n");
    assert_eq!(code, 0);
    assert_eq!(out, "only\x1b[1;31m1\x1b[mdigit\n");

    let (out2, code2) = run_grep_stdin(&["--color=always", "-E", r"\d+"], "a 12 b 34\n");
    assert_eq!(code2, 0);
    assert_eq!(out2, "a \x1b[1;31m12\x1b[m b \x1b[1;31m34\x1b[m\n");

    // Piped stdout is not a TTY, so --color=auto and --color=never produce plain output
    let (out3, _) = run_grep_stdin(&["--color=auto", "-E", r"\d"], "only1digit\n");
    assert_eq!(out3, "only1digit\n");
    let (out4, _) = run_grep_stdin(&["--color=never", "-E", r"\d"], "only1digit\n");
    assert_eq!(out4, "only1digit\n");
}
