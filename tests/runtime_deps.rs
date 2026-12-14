//! The init calls a tool only through a constant that build.rs generates from
//! `runtime-deps`, so the image build can check that the initramfs has it.

use std::fs;
use std::path::Path;

const TOOL_DIRS: [&str; 4] = ["\"/bin/", "\"/sbin/", "\"/usr/bin/", "\"/usr/sbin/"];
/// The init of the rootfs, which `switch_root` starts. It is not part of the
/// initramfs.
const ALLOWED: [&str; 1] = ["\"/sbin/init\""];

#[test]
fn tool_paths_come_from_runtime_deps() {
    let mut found = Vec::new();
    scan(
        &Path::new(env!("CARGO_MANIFEST_DIR")).join("src"),
        &mut found,
    );
    assert!(
        found.is_empty(),
        "add these tools to runtime-deps and use the generated constant:\n{}",
        found.join("\n")
    );
}

fn scan(dir: &Path, found: &mut Vec<String>) {
    let mut entries: Vec<_> = fs::read_dir(dir)
        .unwrap()
        .map(|entry| entry.unwrap().path())
        .collect();
    entries.sort();
    for path in entries {
        if path.is_dir() {
            scan(&path, found);
        } else if path.extension().is_some_and(|ext| ext == "rs") {
            scan_file(&path, found);
        }
    }
}

/// Reports each tool path literal outside comments and test modules.
fn scan_file(path: &Path, found: &mut Vec<String>) {
    let text = fs::read_to_string(path).unwrap();
    // Brace depth while inside a test module.
    let mut test_depth: Option<i32> = None;
    for (i, line) in text.lines().enumerate() {
        let code = line.trim_start();
        if let Some(depth) = test_depth.as_mut() {
            *depth += brace_balance(line);
            if *depth <= 0 {
                test_depth = None;
            }
            continue;
        }
        if is_test_module(code) {
            test_depth = Some(brace_balance(line));
            continue;
        }
        if code.starts_with("//") {
            continue;
        }
        let is_tool_path = TOOL_DIRS.iter().any(|dir| line.contains(dir));
        if is_tool_path && !ALLOWED.iter().any(|allowed| line.contains(allowed)) {
            found.push(format!("{}:{}: {code}", path.display(), i + 1));
        }
    }
}

fn is_test_module(code: &str) -> bool {
    let code = code.strip_prefix("pub(crate) ").unwrap_or(code);
    code.strip_prefix("mod ")
        .is_some_and(|rest| rest.ends_with('{') && rest.contains("test"))
}

fn brace_balance(line: &str) -> i32 {
    line.chars()
        .map(|c| match c {
            '{' => 1,
            '}' => -1,
            _ => 0,
        })
        .sum()
}
