use std::path::{Component, Path, PathBuf};

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug)]
pub enum Severity {
    Error,
    Warning,
    Note,
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Issue {
    pub severity: Severity,
    pub file: Option<PathBuf>,
    // 1-based, 0 when the compiler gave no position
    pub line: u32,
    pub column: u32,
    pub message: String,
    // the build step that printed it
    pub step: String,
}

const KINDS: [(&str, Severity); 4] = [
    (": fatal error: ", Severity::Error),
    (": error: ", Severity::Error),
    (": warning: ", Severity::Warning),
    (": note: ", Severity::Note),
];

// the severity word of a clang or gcc line and the pieces around it
pub fn classify(line: &str) -> Option<(Severity, &str, &str)> {
    let mut best: Option<(usize, &str, Severity)> = None;
    for (pat, sev) in KINDS {
        if let Some(i) = line.find(pat) {
            if best.map_or(true, |(j, _, _)| i < j) {
                best = Some((i, pat, sev));
            }
        }
    }
    let (i, pat, sev) = best?;
    Some((sev, &line[..i], &line[i + pat.len()..]))
}

// "file:12:5" and "file:12" give a position, anything else is a tool name such as clang or ld
pub fn split_location(loc: &str) -> Option<(&str, u32, u32)> {
    let (rest, last) = loc.rsplit_once(':')?;
    let last: u32 = last.parse().ok()?;
    if let Some((file, mid)) = rest.rsplit_once(':') {
        if let Ok(line) = mid.parse::<u32>() {
            return (!file.is_empty()).then_some((file, line, last));
        }
    }
    (!rest.is_empty() && !rest.contains(char::is_whitespace)).then_some((rest, last, 0))
}

// a path made absolute against root without touching the disk, so ./a/../b.c and b.c are one file
pub fn resolve(root: &Path, file: &str) -> PathBuf {
    let p = Path::new(file);
    let joined = if p.is_absolute() { p.to_path_buf() } else { root.join(p) };
    let mut out = PathBuf::new();
    for c in joined.components() {
        match c {
            Component::CurDir => {}
            Component::ParentDir => {
                if !out.pop() {
                    out.push("..");
                }
            }
            other => out.push(other.as_os_str()),
        }
    }
    out
}

pub fn parse(text: &str, step: &str, root: &Path) -> Vec<Issue> {
    let mut out = Vec::new();
    for line in text.lines() {
        let Some((severity, loc, message)) = classify(line) else { continue };
        let (file, line_no, column) = match split_location(loc) {
            Some((f, l, c)) => (Some(resolve(root, f)), l, c),
            None => (None, 0, 0),
        };
        out.push(Issue { severity, file, line: line_no, column, message: message.trim().to_string(), step: step.to_string() });
    }
    out
}


// what a person can do with a diagnostic, in the shortest sentence that is still useful. this is a
// set of careful guesses, not a compiler: the file and line are always the thing to open first.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Hint {
    Fix,
    Check,
    Wait,
    Info,
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Advice {
    pub hint: Hint,
    pub title: String,
    pub detail: String,
}

fn has(text: &str, needles: &[&str]) -> bool {
    needles.iter().any(|n| text.contains(n))
}

pub fn advise(issue: &Issue) -> Advice {
    let msg = issue.message.to_lowercase();
    let (hint, title, detail) = if has(&msg, &["file not found", "no such file", "cannot find", "not found:"] ) {
        (Hint::Fix, "A file or header is missing", "Check the path and the include folders. In meow.toml a header is found when its folder is in cflags, usually with -I include, and paths are relative to the project root.")
    } else if has(&msg, &["undefined symbol", "undefined reference", "unresolved external"]) {
        (Hint::Fix, "Something is declared but not linked", "Add the library or framework to ldflags, or name the target that provides it in needs. A symbol from a private header can also be missing from the slice.")
    } else if has(&msg, &["duplicate symbol", "multiple definition"]) {
        (Hint::Fix, "One symbol is defined twice", "The same source may be built into two targets or two slices. Keep one definition, or let the other target link to it with needs.")
    } else if has(&msg, &["incompatible architecture", "armv7", "arm64", "building for", "wrong architecture"]) {
        (Hint::Check, "A slice and a binary disagree", "Open meow.toml and compare slices with the file that was linked. A universal build needs both armv7 and arm64 objects; a thin prebuilt library only has the one it was made for.")
    } else if has(&msg, &["framework not found", "library not found", "cannot open shared object", "-l"]) {
        (Hint::Fix, "A framework or library is not there", "Add the framework or -l flag to ldflags, or install the SDK that carries it. On a device the library must also exist below /usr/lib.")
    } else if has(&msg, &["signature", "codesign", "entitlement", "provision", "signing"]) {
        (Hint::Check, "Signing is not accepted", "Check sign and entitlements in meow.toml. A package for a real phone needs a matching identity; a simulator or Brighton may not check the signature at all.")
    } else if has(&msg, &["permission denied"]) {
        (Hint::Fix, "A file cannot be read or written", "The path belongs to another user, is read-only, or the build folder is owned by root. A clean build in a folder you own usually fixes it.")
    } else if has(&msg, &["no space left", "disk full"]) {
        (Hint::Fix, "The disk is full", "Clean the build folder or the shared cache, then build again. A full disk also truncates a package that looked successful.")
    } else if has(&msg, &["deprecated"]) {
        (Hint::Info, "The API still works but is old", "The build succeeds. Replace the call when the deployment target no longer needs the old system, not before.")
    } else if has(&msg, &["unused variable", "unused function", "unused parameter", "unused result"]) {
        (Hint::Info, "A harmless warning", "The build succeeds. Remove the value or mark it used only when the code is settled; a warning is cheaper than a broken edit.")
    } else if has(&msg, &["expected", "unexpected", "missing", "syntax"]) && issue.line > 0 {
        (Hint::Fix, "Open the line above this one", "A syntax error often points one line past the real break, especially after a macro. Read the statement that ends before the reported line.")
    } else if issue.line > 0 {
        (Hint::Check, "Open the file at the reported line", "The message names the file and line. Read the code around it and the command that produced it in the build log.")
    } else {
        (Hint::Check, "Read the tool output around this line", "A line without a position is about the tool, the link, or the package rather than one source file. The build log shows the command just before it.")
    };
    Advice { hint, title: title.to_string(), detail: detail.to_string() }
}

// the first error is the one worth fixing: later ones are often its echoes
pub fn first_error(issues: &[Issue]) -> Option<(usize, &Issue)> {
    issues.iter().enumerate().find(|(_, i)| i.severity == Severity::Error).or_else(|| issues.iter().enumerate().next())
}

pub fn build_advice(issues: &[Issue]) -> Option<Advice> {
    let (_, issue) = first_error(issues)?;
    let mut advice = advise(issue);
    let errors = issues.iter().filter(|i| i.severity == Severity::Error).count();
    if errors > 1 {
        advice.detail.push_str(&format!(" Fixing the first error often clears the other {}.", errors - 1));
    }
    Some(advice)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn clang_lines_with_a_position() {
        let root = Path::new("/p");
        let got = parse("src/main.m:12:5: warning: unused variable 'x' [-Wunused-variable]\n", "cc arm64 src/main.m", root);
        assert_eq!(got.len(), 1);
        assert_eq!(got[0].severity, Severity::Warning);
        assert_eq!(got[0].file.as_deref(), Some(Path::new("/p/src/main.m")));
        assert_eq!((got[0].line, got[0].column), (12, 5));
        assert_eq!(got[0].message, "unused variable 'x' [-Wunused-variable]");
        assert_eq!(got[0].step, "cc arm64 src/main.m");
    }

    #[test]
    fn absolute_paths_and_errors_and_notes() {
        let text = "/a/b.c:3:1: fatal error: 'x.h' file not found\n/a/b.c:9:2: note: expanded from macro\n/a/b.c:7: error: expected ';'\n";
        let got = parse(text, "s", Path::new("/p"));
        let kinds: Vec<_> = got.iter().map(|i| (i.severity, i.line, i.column)).collect();
        assert_eq!(kinds, [(Severity::Error, 3, 1), (Severity::Note, 9, 2), (Severity::Error, 7, 0)]);
        assert_eq!(got[0].file.as_deref(), Some(Path::new("/a/b.c")));
    }

    #[test]
    fn tool_errors_have_no_position() {
        let got = parse("clang: error: linker command failed with exit code 1\nld: warning: ignoring file\n", "ld", Path::new("/p"));
        assert_eq!(got.len(), 2);
        assert!(got.iter().all(|i| i.file.is_none() && i.line == 0));
        assert_eq!(got[0].severity, Severity::Error);
    }

    #[test]
    fn source_excerpts_and_plain_output_are_not_issues() {
        let text = "In file included from a.c:1:\n   12 |   int x;\n      |       ^\n1 warning generated.\nbuilt ok\n";
        assert!(parse(text, "s", Path::new("/p")).is_empty());
    }

    #[test]
    fn the_earliest_severity_wins() {
        let (sev, loc, msg) = classify("a.c:1:1: error: bad: warning: text").unwrap();
        assert_eq!((sev, loc, msg), (Severity::Error, "a.c:1:1", "bad: warning: text"));
    }

    #[test]
    fn paths_are_joined_to_the_root_without_dots() {
        let root = Path::new("/p");
        assert_eq!(resolve(root, "./src/../src/a.c"), Path::new("/p/src/a.c"));
        assert_eq!(resolve(root, "../x/b.c"), Path::new("/x/b.c"));
        assert_eq!(resolve(root, "/abs/./c.c"), Path::new("/abs/c.c"));
        let got = parse("./src/a.c:1:1: error: x\n", "s", root);
        assert_eq!(got[0].file.as_deref(), Some(Path::new("/p/src/a.c")));
    }

    #[test]
    fn locations() {
        assert_eq!(split_location("a/b.c:12:5"), Some(("a/b.c", 12, 5)));
        assert_eq!(split_location("a/b.c:12"), Some(("a/b.c", 12, 0)));
        assert_eq!(split_location("clang"), None);
        assert_eq!(split_location("two words:3"), None);
        assert_eq!(split_location(":3:4"), None);
    }

    #[test]
    fn a_missing_header_names_the_include_folder() {
        let issue = Issue { severity: Severity::Error, file: Some(PathBuf::from("/p/a.m")), line: 3, column: 1, message: "'UIKit/UIKit.h' file not found".to_string(), step: "cc".to_string() };
        let advice = advise(&issue);
        assert_eq!(advice.hint, Hint::Fix);
        assert!(advice.detail.contains("cflags"));
    }

    #[test]
    fn a_linker_problem_points_at_needs_or_ldflags() {
        let issue = Issue { severity: Severity::Error, file: None, line: 0, column: 0, message: "Undefined symbols for architecture arm64: _OBJC_CLASS_$_Foo".to_string(), step: "ld".to_string() };
        let advice = advise(&issue);
        assert!(advice.title.contains("not linked"));
        assert!(advice.detail.contains("needs"));
    }

    #[test]
    fn warnings_stay_calm() {
        let issue = Issue { severity: Severity::Warning, file: Some(PathBuf::from("/p/a.c")), line: 9, column: 2, message: "unused variable 'x' [-Wunused-variable]".to_string(), step: "cc".to_string() };
        assert_eq!(advise(&issue).hint, Hint::Info);
    }

    #[test]
    fn the_first_error_leads_the_advice() {
        let issues = vec![
            Issue { severity: Severity::Warning, file: None, line: 0, column: 0, message: "unused".to_string(), step: "cc".to_string() },
            Issue { severity: Severity::Error, file: None, line: 0, column: 0, message: "file not found".to_string(), step: "cc".to_string() },
            Issue { severity: Severity::Error, file: None, line: 0, column: 0, message: "more".to_string(), step: "cc".to_string() },
        ];
        let advice = build_advice(&issues).unwrap();
        assert!(advice.detail.contains("other 1"));
    }
}
