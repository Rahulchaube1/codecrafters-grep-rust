use std::env;
use std::fs;
use std::io::{self, BufRead, IsTerminal};
use std::path::{Path, PathBuf};
use std::process;

use codecrafters_grep::regex::Regex;

#[derive(Clone, Copy, PartialEq, Eq)]
enum ColorMode {
    Never,
    Always,
    Auto,
}

fn main() {
    let args: Vec<String> = env::args().collect();
    let mut pattern: Option<String> = None;
    let mut only_matching = false;
    let mut recursive = false;
    let mut color_mode = ColorMode::Never;
    let mut targets: Vec<String> = Vec::new();

    let mut i = 1;
    while i < args.len() {
        let arg = args[i].as_str();
        if arg == "-E" {
            if let Some(p) = args.get(i + 1) {
                pattern = Some(p.clone());
                i += 2;
            } else {
                eprintln!("missing pattern after -E");
                process::exit(2);
            }
        } else if arg == "-o" {
            only_matching = true;
            i += 1;
        } else if arg == "-r" {
            recursive = true;
            i += 1;
        } else if let Some(val) = arg.strip_prefix("--color=") {
            color_mode = parse_color_mode(val);
            i += 1;
        } else if arg == "--color" {
            if let Some(next) = args.get(i + 1) {
                if matches!(next.as_str(), "always" | "never" | "auto") {
                    color_mode = parse_color_mode(next);
                    i += 2;
                    continue;
                }
            }
            color_mode = ColorMode::Auto;
            i += 1;
        } else {
            if pattern.is_none() {
                pattern = Some(arg.to_string());
            } else {
                targets.push(arg.to_string());
            }
            i += 1;
        }
    }

    let Some(pat) = pattern else {
        eprintln!("usage: codecrafters-grep [-r] [-o] [--color=MODE] -E <pattern> [files...]");
        process::exit(2);
    };

    let regex = match Regex::compile(&pat) {
        Ok(r) => r,
        Err(e) => {
            eprintln!("regex compile error: {e}");
            process::exit(2);
        }
    };

    let use_color = match color_mode {
        ColorMode::Always => true,
        ColorMode::Never => false,
        ColorMode::Auto => io::stdout().is_terminal(),
    };

    let mut matched_any = false;

    if targets.is_empty() {
        let stdin = io::stdin();
        for line in stdin.lock().lines() {
            let Ok(line) = line else { break };
            if process_line(&regex, &line, None, only_matching, use_color) {
                matched_any = true;
            }
        }
    } else {
        let mut files = Vec::new();
        for target in &targets {
            let p = PathBuf::from(target);
            if recursive && p.is_dir() {
                collect_files_recursive(&p, &mut files);
            } else {
                files.push(p);
            }
        }
        let show_filename = recursive || files.len() > 1;
        for file_path in files {
            let Ok(content) = fs::read_to_string(&file_path) else {
                continue;
            };
            let prefix = if show_filename {
                Some(file_path.to_string_lossy().into_owned())
            } else {
                None
            };
            for line in content.lines() {
                if process_line(&regex, line, prefix.as_deref(), only_matching, use_color) {
                    matched_any = true;
                }
            }
        }
    }

    process::exit(if matched_any { 0 } else { 1 });
}

fn parse_color_mode(val: &str) -> ColorMode {
    match val {
        "always" => ColorMode::Always,
        "auto" => ColorMode::Auto,
        _ => ColorMode::Never,
    }
}

fn process_line(
    regex: &Regex,
    line: &str,
    prefix: Option<&str>,
    only_matching: bool,
    use_color: bool,
) -> bool {
    let matches = regex.find_all(line);
    if matches.is_empty() {
        return false;
    }

    let chars: Vec<char> = line.chars().collect();
    if only_matching {
        for (s, e) in matches {
            let sub: String = chars[s..e].iter().collect();
            let rendered = if use_color {
                format!("\x1b[1;31m{sub}\x1b[m")
            } else {
                sub
            };
            match prefix {
                Some(p) => println!("{p}:{rendered}"),
                None => println!("{rendered}"),
            }
        }
    } else if use_color {
        let mut out = String::with_capacity(line.len() + matches.len() * 12);
        let mut cursor = 0usize;
        for (s, e) in matches {
            if s > cursor {
                out.extend(&chars[cursor..s]);
            }
            if e > s {
                out.push_str("\x1b[1;31m");
                out.extend(&chars[s..e]);
                out.push_str("\x1b[m");
            }
            cursor = e;
        }
        if cursor < chars.len() {
            out.extend(&chars[cursor..]);
        }
        match prefix {
            Some(p) => println!("{p}:{out}"),
            None => println!("{out}"),
        }
    } else {
        match prefix {
            Some(p) => println!("{p}:{line}"),
            None => println!("{line}"),
        }
    }
    true
}

fn collect_files_recursive(dir: &Path, out: &mut Vec<PathBuf>) {
    let Ok(entries) = fs::read_dir(dir) else {
        return;
    };
    let mut paths: Vec<PathBuf> = entries.flatten().map(|e| e.path()).collect();
    paths.sort();
    for p in paths {
        if p.is_dir() {
            collect_files_recursive(&p, out);
        } else if p.is_file() {
            out.push(p);
        }
    }
}
