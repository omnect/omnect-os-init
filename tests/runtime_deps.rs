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

#[test]
fn module_with_test_in_its_name_is_scanned() {
    let text = "mod attestation {\n    const A: &str = \"/bin/a\";\n}\n";
    assert_eq!(tool_paths(text), [(2, "const A: &str = \"/bin/a\";")]);
}

#[test]
fn module_that_can_be_in_the_init_is_scanned() {
    for cfg in [
        "#[cfg(any(test, feature = \"test-utils\"))]",
        "#[cfg(not(test))]",
    ] {
        let text = format!("{cfg}\nmod x {{\n    const A: &str = \"/bin/a\";\n}}\n");
        assert_eq!(
            tool_paths(&text),
            [(3, "const A: &str = \"/bin/a\";")],
            "{cfg}"
        );
    }
}

#[test]
fn comment_after_the_closing_brace_ends_the_test_module() {
    let text = "#[cfg(test)]\nmod tests {\n} // tests\nconst A: &str = \"/bin/a\";\n}\n";
    assert_eq!(tool_paths(text), [(4, "const A: &str = \"/bin/a\";")]);
}

#[test]
fn test_module_is_skipped_up_to_its_end() {
    for cfg in ["#[cfg(test)]", "#[cfg(all(test, feature = \"grub\"))]"] {
        for module in [
            "mod checks {",
            "pub mod checks {",
            "pub(crate) mod checks {",
        ] {
            let text = format!(
                "{cfg}\n{module}\n    const A: &str = \"/bin/a\";\n    const B: char = '{{';\n}}\nconst C: &str = \"/bin/c\";\n"
            );
            assert_eq!(
                tool_paths(&text),
                [(6, "const C: &str = \"/bin/c\";")],
                "{cfg} {module}"
            );
        }
    }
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

fn scan_file(path: &Path, found: &mut Vec<String>) {
    let text = fs::read_to_string(path).unwrap();
    for (line, code) in tool_paths(&text) {
        found.push(format!("{}:{line}: {code}", path.display()));
    }
}

/// Returns line number and code of each tool path literal outside comments and
/// test modules.
fn tool_paths(text: &str) -> Vec<(usize, &str)> {
    let mut found = Vec::new();
    // Start of the closing line of the test module the scan is in. rustfmt puts
    // it at the indentation of the `mod` line.
    let mut module_end: Option<String> = None;
    let mut previous = "";
    for (i, line) in text.lines().enumerate() {
        let code = line.trim_start();
        let after_test_cfg = is_test_cfg(previous);
        previous = code;
        if let Some(end) = &module_end {
            if line.starts_with(end.as_str()) {
                module_end = None;
            }
            continue;
        }
        if after_test_cfg && code.contains("mod ") && code.ends_with('{') {
            let indent = &line[..line.len() - code.len()];
            module_end = Some(format!("{indent}}}"));
            continue;
        }
        if code.starts_with("//") {
            continue;
        }
        let is_tool_path = TOOL_DIRS.iter().any(|dir| line.contains(dir));
        if is_tool_path && !ALLOWED.iter().any(|allowed| line.contains(allowed)) {
            found.push((i + 1, code));
        }
    }
    assert!(module_end.is_none(), "end of a test module not found");
    found
}

/// `cfg(any(test, ...))` does not count: that code can be in the init.
fn is_test_cfg(code: &str) -> bool {
    code == "#[cfg(test)]" || code.starts_with("#[cfg(all(test,")
}
