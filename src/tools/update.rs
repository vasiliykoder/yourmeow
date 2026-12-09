// Update the installed yourmeow from this fork's GitHub releases.
//
// The archive for the host is downloaded from the latest release, checked
// against the published SHA256SUMS and then swapped in place of the running
// binary. macOS has no prebuilt archive, so it points at a source build.

use std::fs;
use std::path::{Path, PathBuf};

pub const REPO: &str = "vasiliykoder/yourmeow";

#[derive(Debug)]
pub struct Spec {
    pub check: bool,
    pub force: bool,
    pub version: Option<String>,
    pub repo: String,
    pub to: Option<PathBuf>,
}

pub fn parse_args(args: &[String]) -> Result<Spec, String> {
    let mut spec = Spec { check: false, force: false, version: None, repo: REPO.to_string(), to: None };
    let mut i = 0;
    let take = |i: &mut usize, flag: &str| -> Result<String, String> {
        *i += 1;
        args.get(*i).cloned().ok_or_else(|| format!("update: {} needs a value", flag))
    };
    while i < args.len() {
        match args[i].as_str() {
            "--check" => spec.check = true,
            "--force" => spec.force = true,
            "--version" => spec.version = Some(take(&mut i, "--version")?),
            "--repo" => spec.repo = take(&mut i, "--repo")?,
            "--to" => spec.to = Some(PathBuf::from(take(&mut i, "--to")?)),
            other => return Err(format!("update: unknown argument {}", other)),
        }
        i += 1;
    }
    Ok(spec)
}

// the asset suffix a release carries for one `os/arch` pair
pub fn asset_suffix(platform: &str) -> Result<&'static str, String> {
    let (os, arch) = platform.split_once('/').ok_or_else(|| format!("bad platform {:?}", platform))?;
    match (os, arch) {
        ("linux", "x86_64") => Ok("linux-x86_64.tar.gz"),
        ("linux", "aarch64") => Ok("linux-aarch64.tar.gz"),
        ("windows", "x86_64") => Ok("windows-x86_64.zip"),
        ("macos", _) => Err("there is no prebuilt macOS binary; build it from source with `cargo build --locked --release`".to_string()),
        _ => Err(format!("there is no prebuilt binary for {}/{}", os, arch)),
    }
}

fn platform() -> String {
    format!("{}/{}", std::env::consts::OS, std::env::consts::ARCH)
}

fn numbers(version: &str) -> Vec<u64> {
    version
        .trim()
        .trim_start_matches(['v', 'V'])
        .split('.')
        .map(|part| part.parse().unwrap_or(0))
        .collect()
}

// true when `latest` is a newer release than `current`, comparing each number
pub fn newer(latest: &str, current: &str) -> bool {
    let (a, b) = (numbers(latest), numbers(current));
    for i in 0..a.len().max(b.len()) {
        let x = *a.get(i).unwrap_or(&0);
        let y = *b.get(i).unwrap_or(&0);
        if x != y {
            return x > y;
        }
    }
    false
}

// the hash for one file in a SHA256SUMS body, `sha256sum` writes "<hex>  <name>"
pub fn hash_for(sums: &str, name: &str) -> Option<String> {
    for line in sums.lines() {
        let mut parts = line.split_whitespace();
        let (Some(hash), Some(file)) = (parts.next(), parts.next()) else { continue };
        let file = file.trim_start_matches('*').trim_start_matches("./");
        if file == name && hash.len() == 64 && hash.chars().all(|c| c.is_ascii_hexdigit()) {
            return Some(hash.to_ascii_lowercase());
        }
    }
    None
}

fn curl(args: &[&str]) -> Result<Vec<u8>, String> {
    let out = std::process::Command::new("curl")
        .args(args)
        .output()
        .map_err(|e| format!("cannot run curl: {}", e))?;
    if !out.status.success() {
        return Err(format!("curl: {}", String::from_utf8_lossy(&out.stderr).trim()));
    }
    Ok(out.stdout)
}

fn latest_tag(repo: &str) -> Result<String, String> {
    let url = format!("https://github.com/{}/releases/latest", repo);
    let head = std::env::temp_dir().join(format!("meow-update-tag-{}.tmp", std::process::id()));
    let out = curl(&["-fsSL", "-o", &head.to_string_lossy(), "-w", "%{url_effective}", &url])?;
    let _ = fs::remove_file(&head);
    let effective = String::from_utf8_lossy(&out).trim().to_string();
    let tag = effective.rsplit('/').next().unwrap_or("").to_string();
    if !tag.starts_with('v') || tag.len() < 2 {
        return Err(format!("could not read the latest release from {}", effective));
    }
    Ok(tag)
}

fn download(url: &str, into: &Path) -> Result<(), String> {
    curl(&["-fsSL", "--retry", "2", "-o", &into.to_string_lossy(), url])?;
    Ok(())
}

fn extract(archive: &Path, into: &Path) -> Result<(), String> {
    fs::create_dir_all(into).map_err(|e| format!("{}: {}", into.display(), e))?;
    let zip = fs::read(archive).map_or(false, |b| b.starts_with(b"PK\x03\x04"));
    // windows ships bsdtar, which reads both zip and tar; unix tools are greedy
    if zip && cfg!(windows) {
        return crate::fetch::run(
            std::process::Command::new("tar").arg("-xf").arg(archive).arg("-C").arg(into),
            "tar",
        );
    }
    crate::fetch::extract(archive, into, 0)
}

fn find_binary(dir: &Path, name: &str) -> Option<PathBuf> {
    fn walk(dir: &Path, name: &str, depth: usize) -> Option<PathBuf> {
        if depth > 4 {
            return None;
        }
        let entries: Vec<PathBuf> = fs::read_dir(dir).ok()?.flatten().map(|e| e.path()).collect();
        let wanted = std::ffi::OsStr::new(name);
        if let Some(hit) = entries.iter().find(|p| p.is_file() && p.file_name().is_some_and(|n| n == wanted)) {
            return Some(hit.clone());
        }
        entries.iter().filter(|p| p.is_dir()).find_map(|p| walk(p, name, depth + 1))
    }
    walk(dir, name, 0)
}

fn install(current: &Path, source: &Path) -> Result<String, String> {
    let name = current.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_else(|| "yourmeow".to_string());
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let dir = current.parent().ok_or_else(|| format!("{} has no parent", current.display()))?;
        let staged = dir.join(format!(".{}.new", name));
        fs::copy(source, &staged).map_err(|e| format!("{}: {} (try sudo)", staged.display(), e))?;
        fs::set_permissions(&staged, PermissionsExt::from_mode(0o755)).map_err(|e| format!("{}: {}", staged.display(), e))?;
        fs::rename(&staged, current).map_err(|e| format!("{}: {} (try sudo)", current.display(), e))?;
        Ok(format!("updated {}", current.display()))
    }
    #[cfg(not(unix))]
    {
        let staged = current.with_file_name(format!(".{}.new", name));
        fs::copy(source, &staged).map_err(|e| format!("{}: {}", staged.display(), e))?;
        Ok(format!("downloaded {}; close yourmeow and replace {} with it", staged.display(), current.display()))
    }
}

pub fn run(spec: &Spec) -> Result<(), String> {
    let suffix = asset_suffix(&platform())?;
    let latest = match &spec.version {
        Some(v) if v.starts_with('v') => v.clone(),
        Some(v) => format!("v{}", v),
        None => latest_tag(&spec.repo)?,
    };
    let current = env!("CARGO_PKG_VERSION");
    if !spec.force && !newer(&latest, current) {
        println!("yourmeow v{} is up to date (latest is {}).", current, latest);
        return Ok(());
    }
    if spec.check {
        println!("yourmeow v{} can update to {}.", current, latest);
        return Ok(());
    }
    println!("updating yourmeow v{} -> {}", current, latest);

    let base = format!("https://github.com/{}/releases/download/{}", spec.repo, latest);
    let asset = format!("yourmeow-{}-{}", latest, suffix);
    let work = std::env::temp_dir().join(format!("meow-update-{}", std::process::id()));
    let _ = fs::remove_dir_all(&work);
    fs::create_dir_all(&work).map_err(|e| format!("{}: {}", work.display(), e))?;

    let sums_path = work.join("SHA256SUMS");
    download(&format!("{}/SHA256SUMS", base), &sums_path)?;
    let sums = fs::read_to_string(&sums_path).map_err(|e| format!("{}: {}", sums_path.display(), e))?;
    let sha = hash_for(&sums, &asset).ok_or_else(|| format!("{} is not listed in SHA256SUMS", asset))?;

    let cache = work.join("cache");
    let archive = crate::fetch::download(&format!("{}/{}", base, asset), &sha, &cache)?;
    let unpack = work.join("unpack");
    extract(&archive, &unpack)?;

    let exe = if cfg!(windows) { "yourmeow.exe" } else { "yourmeow" };
    let fresh = find_binary(&unpack, exe).ok_or_else(|| format!("the archive has no {}", exe))?;
    let target = match &spec.to {
        Some(path) => path.clone(),
        None => std::env::current_exe().map_err(|e| format!("cannot find the running yourmeow: {}", e))?,
    };
    let message = install(&target, &fresh)?;
    let _ = fs::remove_dir_all(&work);
    println!("{}", message);
    println!("yourmeow {} is ready.", latest);
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn assets_follow_the_release_names() {
        assert_eq!(asset_suffix("linux/x86_64").unwrap(), "linux-x86_64.tar.gz");
        assert_eq!(asset_suffix("linux/aarch64").unwrap(), "linux-aarch64.tar.gz");
        assert_eq!(asset_suffix("windows/x86_64").unwrap(), "windows-x86_64.zip");
        assert!(asset_suffix("macos/aarch64").unwrap_err().contains("build it from source"));
        assert!(asset_suffix("linux/riscv64").is_err());
        assert!(asset_suffix("linux").is_err());
    }

    #[test]
    fn versions_compare_by_number() {
        assert!(newer("v3.0.2", "3.0.1"));
        assert!(!newer("v3.0.1", "3.0.1"));
        assert!(newer("v3.1", "3.0.9"));
        assert!(newer("v10.0.0", "9.9.9"));
        assert!(!newer("v3.0.1", "v3.0.10"));
    }

    #[test]
    fn sums_pick_the_named_file() {
        let sums = "1111111111111111111111111111111111111111111111111111111111111111  yourmeow-v3.0.2-linux-aarch64.tar.gz\n\
                    2222222222222222222222222222222222222222222222222222222222222222 *yourmeow-v3.0.2-linux-x86_64.tar.gz\n";
        assert_eq!(
            hash_for(sums, "yourmeow-v3.0.2-linux-x86_64.tar.gz").unwrap(),
            "2".repeat(64)
        );
        assert!(hash_for(sums, "yourmeow-v3.0.2-windows-x86_64.zip").is_none());
        assert!(hash_for("not a checksum", "x").is_none());
    }

    #[test]
    fn arguments_are_checked() {
        let a = |v: &[&str]| v.iter().map(|s| s.to_string()).collect::<Vec<_>>();
        let spec = parse_args(&a(&["--check", "--version", "v3.0.2", "--to", "/tmp/x"])).unwrap();
        assert!(spec.check);
        assert_eq!(spec.version.as_deref(), Some("v3.0.2"));
        assert!(parse_args(&a(&["--version"])).is_err());
        assert!(parse_args(&a(&["--nope"])).is_err());
    }
}
