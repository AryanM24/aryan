use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

fn root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
}

fn files_in(dir: &str) -> Vec<PathBuf> {
    let mut v: Vec<PathBuf> = fs::read_dir(root().join(dir))
        .map(|rd| {
            rd.filter_map(|e| e.ok())
                .map(|e| e.path())
                .filter(|p| p.extension().map(|x| x == "aryan" || x == "ary").unwrap_or(false))
                .collect()
        })
        .unwrap_or_default();
    v.sort();
    v
}

fn aryan() -> Command {
    let mut c = Command::new(env!("CARGO_BIN_EXE_aryan"));
    c.env("NO_COLOR", "1");
    c
}

fn first_diff(expected: &str, actual: &str) -> String {
    let e: Vec<&str> = expected.lines().collect();
    let a: Vec<&str> = actual.lines().collect();
    for i in 0..e.len().max(a.len()) {
        let el = e.get(i).copied();
        let al = a.get(i).copied();
        if el != al {
            return format!(
                "  first difference at line {}:\n    expected: {:?}\n    actual:   {:?}",
                i + 1,
                el.unwrap_or("<end of output>"),
                al.unwrap_or("<end of output>")
            );
        }
    }
    "  outputs differ only in trailing whitespace/newlines".to_string()
}

#[test]
fn cases_produce_expected_output() {
    let mut failures = Vec::new();
    let mut count = 0;
    for path in files_in("tests/cases") {
        count += 1;
        let name = path.file_stem().unwrap().to_string_lossy().to_string();
        let out_path = path.with_extension("out");
        let expected = match fs::read_to_string(&out_path) {
            Ok(s) => s,
            Err(_) => {
                failures.push(format!("[{}] missing {}", name, out_path.display()));
                continue;
            }
        };
        // ARYAN_TEST_SAFE=1 runs every case under AddressSanitizer + UBSan (`--safe`)
        let mut cmd = aryan();
        cmd.arg("run");
        if std::env::var_os("ARYAN_TEST_SAFE").is_some() {
            cmd.arg("--safe");
        }
        let out = cmd.arg(&path).output().expect("failed to launch aryan");
        let actual = String::from_utf8_lossy(&out.stdout).to_string();
        if actual != expected {
            failures.push(format!(
                "[{}] stdout mismatch\n{}\n  stderr: {}",
                name,
                first_diff(&expected, &actual),
                String::from_utf8_lossy(&out.stderr).trim()
            ));
        }
    }
    assert!(count > 0, "no test cases found");
    if !failures.is_empty() {
        panic!("{} of {} cases failed:\n\n{}", failures.len(), count, failures.join("\n\n"));
    }
}

#[test]
fn errors_are_rejected_with_expected_message() {
    let mut failures = Vec::new();
    let mut count = 0;
    for path in files_in("tests/errors") {
        count += 1;
        let name = path.file_stem().unwrap().to_string_lossy().to_string();
        let src = fs::read_to_string(&path).unwrap();
        let first = src.lines().next().unwrap_or("");
        let expect = match first.strip_prefix("# expect:") {
            Some(s) => s.trim().to_string(),
            None => {
                failures.push(format!("[{}] first line must be `# expect: <text>`", name));
                continue;
            }
        };
        let out = aryan().arg("check").arg(&path).output().expect("failed to launch aryan");
        let stderr = String::from_utf8_lossy(&out.stderr).to_string();
        if out.status.success() {
            failures.push(format!("[{}] check unexpectedly succeeded", name));
        } else if !stderr.contains(&expect) {
            failures.push(format!(
                "[{}] stderr does not contain {:?}\n  stderr: {}",
                name,
                expect,
                stderr.trim()
            ));
        }
    }
    assert!(count > 0, "no error cases found");
    if !failures.is_empty() {
        panic!("{} of {} error cases failed:\n\n{}", failures.len(), count, failures.join("\n\n"));
    }
}

#[test]
fn examples_type_check() {
    let mut failures = Vec::new();
    let mut all = files_in("examples");
    all.extend(files_in("examples/learn"));
    for path in all {
        let out = aryan().arg("check").arg(&path).output().expect("failed to launch aryan");
        if !out.status.success() {
            failures.push(format!(
                "[{}] {}",
                Path::new(&path).file_name().unwrap().to_string_lossy(),
                String::from_utf8_lossy(&out.stderr).trim()
            ));
        }
    }
    if !failures.is_empty() {
        panic!("{} examples failed to check:\n\n{}", failures.len(), failures.join("\n\n"));
    }
}
