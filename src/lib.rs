// the version of the meow package, the window shows the same one
pub const VERSION: &str = env!("CARGO_PKG_VERSION");

// the binary the internal commands run with. the desktop shell sets MEOW_SELF to the command line
// tool beside it, so packaging and verification work from the window too; otherwise the running
// executable is the tool.
pub fn self_exe() -> Result<std::path::PathBuf, String> {
    if let Some(path) = std::env::var_os("MEOW_SELF") {
        let path = std::path::PathBuf::from(path);
        if path.is_file() {
            return Ok(path);
        }
    }
    std::env::current_exe().map_err(|e| format!("cannot find the meow binary: {e}"))
}

pub mod build;
pub mod logos;
pub mod media;
pub mod migrate;
pub mod package;
pub mod plist;
pub mod project;
pub mod tools;
pub mod ui;

// the modules call each other as crate::config, crate::cache and so on
pub use build::{cache, depfile, plan, sched, state};
pub use media::{image, imgjob, png, svg};
pub use package::{deflate, md5, pack, sha, tar, zip};
pub use project::{config, ios, kinds, new};
pub use tools::{fetch, install, macho, sdkget, sdkthin, setup, toolchain, update};
