use std::env;
use std::fs;
use std::io::{self, BufRead};
use std::path::{Path, PathBuf};
use std::process;

use codecrafters_grep::regex::Regex;

fn main() {
    let args: Vec<String> = env::args().collect();
    let mut pattern: Option<String> = None;
    let mut only_matching = false;
    let mut recursive = false;
    let mut targets: Vec<String> = Vec::new();

    let mut i = 1;
    while i < args.len() {
        match args[i].as_str() {
            "-E" => {
                if let Some(p) = args.get(i + 1) {
                    pattern = Some(p.clone());
                    i += 2;
                } else {
                    eprintln!("missing pattern after -E");
                    process::exit(2);
                }
            }
            "-o" => {
                only_matching = true;
                i += 1;
            }
            "-r" => {
                recursive = true;
                i += 1;
            }
            other => {
                if pattern.is_none() {
                    pattern = Some(other.to_string());
                } else {
                    targets.push(other.to_string());
                }
                i += 1;
            }
        }
    }

    let Some(pat) = pattern else {
        eprintln!("usage: codecrafters-grep [-r] [-o] -E <pattern> [files...]");
        process::exit(2);
    };

    let regex = match Regex::compile(&pat) {
        Ok(r) => r,
        Err(e) => {
            eprintln!("regex compile error: {e}");
            process::exit(2);
        }
    };

    let mut matched_any = false;

    if targets.is_empty() {
        let stdin = io::stdin();
        for line in stdin.lock().lines() {
            let Ok(line) = line else { break };
            if process_line(&regex, &line, None, only_matching) {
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
                if process_line(&regex, line, prefix.as_deref(), only_matching) {
                    matched_any = true;
                }
            }
        }
    }

    process::exit(if matched_any { 0 } else { 1 });
}

fn process_line(regex: &Regex, line: &str, prefix: Option<&str>, only_matching: bool) -> bool {
    if only_matching {
        let chars: Vec<char> = line.chars().collect();
        let matches = regex.find_all(line);
        if matches.is_empty() {
            return false;
        }
        for (s, e) in matches {
            let sub: String = chars[s..e].iter().collect();
            match prefix {
                Some(p) => println!("{p}:{sub}"),
                None => println!("{sub}"),
            }
        }
        true
    } else if regex.is_match(line) {
        match prefix {
            Some(p) => println!("{p}:{line}"),
            None => println!("{line}"),
        }
        true
    } else {
        false
    }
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
