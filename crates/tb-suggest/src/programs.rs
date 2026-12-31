//! The programs on `PATH` and the words the shell knows itself. Nothing is run.

use std::collections::HashSet;
use std::ffi::OsString;
use std::fs::{self, DirEntry};
use std::path::{Path, PathBuf};

use crate::tokens::Dialect;
use crate::{files, printable};

/// Per folder, so a huge one cannot hold the thread for long.
const ENTRY_LIMIT: usize = 20_000;

#[derive(Clone)]
pub(crate) struct Program {
    pub name: String,
    pub path: PathBuf,
}

struct Folder {
    path: PathBuf,
    /// When it had last changed as it was read, `None` before the first read.
    read_at: Option<Option<std::time::SystemTime>>,
    programs: Vec<Program>,
    /// Files that may not run yet. Allowing one does not change the folder's time.
    waiting: Vec<PathBuf>,
}

pub(crate) struct Scanner(Vec<Folder>);

impl Scanner {
    pub(crate) fn new(path: Option<OsString>) -> Scanner {
        let folders = path.iter().flat_map(std::env::split_paths);
        Scanner(
            folders
                // A relative folder would be read from where templebash
                // started, not from where the shell is.
                .filter(|folder| folder.is_absolute())
                .map(|path| Folder {
                    path,
                    read_at: None,
                    programs: Vec::new(),
                    waiting: Vec::new(),
                })
                .collect(),
        )
    }

    /// One program per name, from the first folder that has it, if a folder
    /// changed or a file in one may run since the last call. Only those are read again.
    pub(crate) fn changed(&mut self) -> Option<Vec<Program>> {
        let mut news = false;
        for folder in &mut self.0 {
            let now = files::changed(&folder.path);
            if folder.read_at != Some(now) || folder.waiting.iter().any(|file| runs(file)) {
                (folder.programs, folder.waiting) = read(&folder.path);
                folder.read_at = Some(now);
                news = true;
            }
        }
        news.then(|| {
            let mut names = HashSet::new();
            self.0
                .iter()
                .flat_map(|folder| &folder.programs)
                .filter(|program| names.insert(&program.name))
                .cloned()
                .collect()
        })
    }
}

/// The programs of a folder, and its files that are not allowed to run.
fn read(folder: &Path) -> (Vec<Program>, Vec<PathBuf>) {
    let entries = fs::read_dir(folder).into_iter().flatten();
    let mut waiting = Vec::new();
    let programs = entries
        .take(ENTRY_LIMIT)
        .flatten()
        .filter_map(|entry| {
            let name = program_name(&entry).filter(|name| printable(name))?;
            let path = entry.path();
            if cfg!(unix) && !runs(&path) {
                waiting.push(path);
                return None;
            }
            Some(Program { name, path })
        })
        .collect();
    (programs, waiting)
}

#[cfg(unix)]
fn runs(file: &Path) -> bool {
    use std::os::unix::fs::PermissionsExt;
    fs::metadata(file).is_ok_and(|about| about.permissions().mode() & 0o111 != 0)
}

/// Windows has no such permission, so no file waits for one.
#[cfg(not(unix))]
fn runs(_: &Path) -> bool {
    false
}

#[cfg(unix)]
fn program_name(entry: &DirEntry) -> Option<String> {
    let about = fs::metadata(entry.path()).ok()?;
    about
        .is_file()
        .then(|| entry.file_name().into_string().ok())
        .flatten()
}

#[cfg(not(unix))]
fn program_name(entry: &DirEntry) -> Option<String> {
    let file = entry.file_name().into_string().ok()?;
    let pathext = std::env::var("PATHEXT").unwrap_or_else(|_| ".COM;.EXE;.BAT;.CMD".into());
    let name = without_extension(&file, &pathext)?;
    // winget installs links, so anything but a folder counts.
    (!entry.file_type().ok()?.is_dir()).then(|| name.to_owned())
}

/// The name Windows runs a file by, if its extension is in `PATHEXT`.
#[cfg(any(not(unix), test))]
fn without_extension<'a>(file: &'a str, pathext: &str) -> Option<&'a str> {
    let (name, extension) = file.rsplit_once('.')?;
    let listed = pathext
        .split(';')
        .filter_map(|listed| listed.strip_prefix('.'))
        .any(|listed| listed.eq_ignore_ascii_case(extension));
    (listed && !name.is_empty()).then_some(name)
}

pub(crate) fn builtins(dialect: Dialect) -> impl Iterator<Item = &'static str> {
    let names = match dialect {
        Dialect::Posix => {
            "alias bg bind break builtin cd command compgen complete continue declare dirs \
             disown echo eval exec exit export false fc fg getopts hash help history jobs kill \
             let local logout popd printf pushd pwd read readonly return set shift shopt source \
             test times trap true type typeset ulimit umask unalias unset wait"
        }
        Dialect::Fish => {
            "abbr alias and argparse begin bg bind block break breakpoint builtin case cd \
             command commandline complete contains continue count echo else emit end eval exec \
             exit fg for funced funcsave function functions history if jobs math not or path \
             printf pwd random read return set set_color source status string switch test time \
             type ulimit wait while"
        }
        Dialect::PowerShell => {
            "Clear-Host Copy-Item ForEach-Object Get-ChildItem Get-Command Get-Content Get-Help \
             Get-Location Get-Process Move-Item New-Item Remove-Item Rename-Item Select-String \
             Set-Location Stop-Process Where-Object Write-Output"
        }
        Dialect::Cmd => {
            "assoc call cd chdir cls copy date del dir echo endlocal erase exit for ftype goto \
             if md mkdir mklink move path pause popd prompt pushd rd rem ren rename rmdir set \
             setlocal shift start time title type ver verify vol"
        }
    };
    names.split_ascii_whitespace()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_program_installed_after_the_first_read_is_found() {
        let folder = tempfile::tempdir().unwrap();
        let mut scanner = Scanner::new(Some(folder.path().into()));
        assert_eq!(scanner.changed().unwrap().len(), 0);
        assert!(scanner.changed().is_none());
        std::thread::sleep(std::time::Duration::from_millis(50));
        let file = folder.path().join("fresh.exe");
        fs::write(&file, "").unwrap();
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            fs::set_permissions(&file, fs::Permissions::from_mode(0o755)).unwrap();
        }
        let found = scanner.changed().unwrap();
        assert_eq!(found[0].path, file);
    }

    #[test]
    fn windows_runs_a_program_by_its_name_without_a_pathext_extension() {
        let name = |file| without_extension(file, ".COM;.EXE;.CMD");
        assert_eq!(name("git.exe"), Some("git"));
        assert_eq!(name("npm.CMD"), Some("npm"));
        assert_eq!(name("a.tar.exe"), Some("a.tar"));
        assert_eq!(name("readme.txt"), None);
        assert_eq!(name(".exe"), None);
    }
}
