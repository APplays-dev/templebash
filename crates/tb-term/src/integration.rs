//! Which shell to run, and how it learns to print prompt marks. The user's files are not edited:
//! bash and zsh get a temporary startup file that runs theirs first and then adds the marks, fish
//! runs its script after theirs, Command
//! Prompt gets them around its `PROMPT` variable, and PowerShell is told to wrap its prompt function
//! once the profile has run.

use std::ffi::OsString;
use std::fs;
use std::path::PathBuf;

use tempfile::TempDir;

use crate::{ShellCommand, facts, fish, foreign};

/// The user's files as bash reads them, then the marks around what they set.
const BASHRC: &str = r#"
__tb_facts=${TB_FACTS-}
unset TB_FACTS
if [ -n "${TB_LOGIN-}" ]; then
  unset TB_LOGIN
  if [ -r /etc/profile ]; then . /etc/profile; fi
  # macOS' profile moves the system's tools before the bundled ones; the user's files come after.
  if [ -n "${TB_BUNDLE_PATH-}" ]; then PATH=$TB_BUNDLE_PATH:$PATH; unset TB_BUNDLE_PATH; fi
  if [ -r ~/.bash_profile ]; then . ~/.bash_profile
  elif [ -r ~/.bash_login ]; then . ~/.bash_login
  elif [ -r ~/.profile ]; then . ~/.profile
  fi
elif [ -r ~/.bashrc ]; then
  . ~/.bashrc
fi

# The DEBUG trap that the user's files set does not see our commands.
__tb_trap=$(trap -p DEBUG)
if [ -n "$__tb_trap" ]; then
  eval "__tb_trap=($__tb_trap)"
  trap -- 'case $BASH_COMMAND in *__tb_*) ;; *)
'"${__tb_trap[2]}"'
;; esac' DEBUG
fi
unset __tb_trap

__tb_status=0
__tb_precmd() {
  __tb_status=$? __tb_pipe=("${PIPESTATUS[@]}")
  # What `__tb_restore` runs: the number of parts, with `!` when the line's status is turned round.
  local i last=0
  for i in "${__tb_pipe[@]}"; do
    if [ "$i" != 0 ] || [[ ! -o pipefail ]]; then last=$i; fi
  done
  __tb_shape=${#__tb_pipe[@]}
  if [ "$last" != "$__tb_status" ]; then
    case $__tb_status$((!last)) in 00 | 11) __tb_shape='!'$__tb_shape ;; *) __tb_shape=1 ;; esac
  fi
  local dir=$PWD
  case $OSTYPE in
    msys* | cygwin*)
      if [ "$PWD" != "${__tb_pwd-}" ]; then __tb_pwd=$PWD; __tb_win=$(pwd -W); fi
      dir=/$__tb_win ;;
  esac
  dir=${dir//\%/%25}
  printf '\033]133;D;%s\007\033]7;file://%s\007\033]133;A\007' "$__tb_status" "${dir//[[:cntrl:]]/}"
  return "$__tb_status"
}
# What `View::shell_facts` reads.
__tb_tell() {
  local history=${HISTFILE-}
  case $history in '' | /*) ;; *) history=$PWD/$history ;; esac
  case $OSTYPE in
    msys* | cygwin*) if [ -n "$history" ]; then history=$(cygpath -w "$history"); fi ;;
  esac
  {
    printf '%s\0' "$history" 0
    # macOS' bash 3.2 has no BASH_ALIASES: the list that `alias -p` prints is run, with a function
    # in place of the builtin.
    (
      alias() { printf '%s\0' "${1%%=*}" "${1#*=}"; }
      eval "$(builtin alias -p)"
    )
    printf '\001\0'
  } >|"$__tb_facts"
}
__tb_mark() {
  if [ -n "${__tb_facts-}" ]; then __tb_tell; __tb_facts=; fi
  case ${PS1-} in
    *'133;B'*) ;;
    *) PS1="${PS1-}"'\[\033]133;B\007\]' ;;
  esac
  return "$__tb_status"
}
# Runs `__tb_mark` when the user's part has set a prompt without the mark, and once for the facts.
# A simple command sets off the DEBUG trap, and a command timer then counts the time at the prompt:
# so the test is a redirection to a file that only exists when there is nothing to do.
__tb_after='{ __tb_noop() { :; }; } 2>/dev/null <"/dev/null${__tb_facts-}${PS1##*133;B*}" || __tb_mark'
# Gives the user's part the `$?` and `PIPESTATUS` of the command line. Only a pipeline written out
# here sets `PIPESTATUS`: a function, `eval` and `source` leave one value. After `&&`, a status that
# is not 0 does not set off the ERR trap.
__tb_ret() { return "$__tb_status"; }
__tb_ok='{ __tb_noop() { :; }; }'
__tb_stages='(exit "${__tb_pipe[0]}")'
__tb_restore='case $__tb_shape in'
for __tb_i in 1 2 3 4 5 6 7; do
  __tb_stages+=" | (exit \"\${__tb_pipe[$__tb_i]}\")"
  __tb_restore+=$'\n'"$((__tb_i + 1))) $__tb_stages && $__tb_ok ;;"
  __tb_restore+=$'\n'"'!$((__tb_i + 1))') ! $__tb_stages && $__tb_ok ;;"
done
__tb_restore+=$'\n'"*) __tb_ret && $__tb_ok ;;"$'\n'esac
# A shell started from this one does not have these functions.
export -n PROMPT_COMMAND
case $(declare -p PROMPT_COMMAND 2>/dev/null) in
  'declare -a'*) PROMPT_COMMAND=(__tb_precmd "${PROMPT_COMMAND[@]}" "$__tb_after") ;;
  *)
    # Bash itself does this between the elements of an array.
    if [ -n "${PROMPT_COMMAND-}" ]; then PROMPT_COMMAND=$__tb_restore$'\n'$PROMPT_COMMAND; fi
    PROMPT_COMMAND=$'__tb_precmd\n'"${PROMPT_COMMAND-}"$'\n'"$__tb_after" ;;
esac
unset __tb_after __tb_restore __tb_stages __tb_ok __tb_i
PS0="${PS0-}"'\033]133;C\007'
# Vi mode leaves Alt+Backspace, which Ctrl+Backspace sends, unbound.
case $(bind -m vi-insert -p 2>/dev/null) in
  *'"\e\C-?":'*) ;;
  *) bind -m vi-insert '"\e\C-?": backward-kill-word' 2>/dev/null ;;
esac
"#;

/// `TB_ZDOTDIR` holds the user's `ZDOTDIR`, empty if they have none. Their files must then see none:
/// `${ZDOTDIR:-...}` and `[[ -z $ZDOTDIR ]]` are how they set one.
const ZSHENV: &str = r#"
__tb_dir=$ZDOTDIR
if [[ -n $TB_ZDOTDIR ]]; then ZDOTDIR=$TB_ZDOTDIR; else unset ZDOTDIR; fi
if [[ -r ${ZDOTDIR:-$HOME}/.zshenv ]]; then . ${ZDOTDIR:-$HOME}/.zshenv; fi
TB_ZDOTDIR=${ZDOTDIR-}
ZDOTDIR=$__tb_dir
"#;

const ZPROFILE: &str = r#"
if [[ -n $TB_ZDOTDIR ]]; then ZDOTDIR=$TB_ZDOTDIR; else unset ZDOTDIR; fi
if [[ -r ${ZDOTDIR:-$HOME}/.zprofile ]]; then . ${ZDOTDIR:-$HOME}/.zprofile; fi
TB_ZDOTDIR=${ZDOTDIR-}
ZDOTDIR=$__tb_dir
"#;

/// Leaves `ZDOTDIR` as the user had it, so zsh reads their `.zlogin` next.
const ZSHRC: &str = r#"
if [[ -n $TB_ZDOTDIR ]]; then ZDOTDIR=$TB_ZDOTDIR; else unset ZDOTDIR; fi
unset TB_ZDOTDIR
# The system's zshrc may have put the history file in the temporary folder.
if [[ $HISTFILE == $__tb_dir/* ]]; then HISTFILE=${ZDOTDIR:-$HOME}/.zsh_history; fi
unset __tb_dir
__tb_facts=${TB_FACTS-}
unset TB_FACTS
if [[ ${ZDOTDIR-} == $HOME ]]; then unset ZDOTDIR; fi
if [[ -r ${ZDOTDIR:-$HOME}/.zshrc ]]; then . ${ZDOTDIR:-$HOME}/.zshrc; fi

# What `View::shell_facts` reads.
__tb_tell() {
  local history=${HISTFILE-}
  if [[ -n $history ]]; then history=${history:a}; fi
  print -rN -- "$history" 0 "${(@kv)aliases}" $'\x01' >| $__tb_facts
}
__tb_precmd() {
  local code=$? dir=${PWD//\%/%25}
  print -n "\e]133;D;$code\a"
  print -rn -- $'\e]7;file://'"${dir//[[:cntrl:]]/}"$'\a'
  print -n '\e]133;A\a'
  if [[ $PS1 != *'133;B'* ]]; then PS1+=$'%{\e]133;B\a%}'; fi
  if [[ -n ${__tb_facts-} ]]; then __tb_tell; __tb_facts=; fi
}
__tb_preexec() { print -n '\e]133;C\a' }
precmd_functions+=(__tb_precmd)
preexec_functions+=(__tb_preexec)
# A theme such as powerlevel10k keeps its own hook after ours and sets the prompt again. The line
# editor starts after all of them, and draws again when the theme changes the prompt later.
__tb_mark_line() {
  if [[ $CONTEXT == start && $PS1 != *'133;B'* ]]; then
    PS1+=$'%{\e]133;B\a%}'
    zle .reset-prompt
  fi
}
zle -N __tb_mark_line
autoload -Uz add-zle-hook-widget
add-zle-hook-widget line-init __tb_mark_line
add-zle-hook-widget line-pre-redraw __tb_mark_line
# Vi mode leaves Alt+Backspace, which Ctrl+Backspace sends, unbound.
if [[ $(bindkey -M viins '^[^?') == *undefined-key ]]; then
  bindkey -M viins '^[^?' backward-kill-word
fi
"#;

/// Command Prompt's codes for the marks before and after the prompt; `$e` is Escape.
const CMD_START: &str = r"$e]133;A$e\";
const CMD_INPUT: &str = r"$e]133;B$e\";

/// A prompt function around the one PowerShell has after the profile. A command given this way is
/// not a script file, so the execution policy stays out of it. The `Write-Error` hands `$?` on to the
/// user's own prompt, and `PS>` is what PowerShell shows for a prompt that returns nothing.
const POWERSHELL: &str = "\
$global:__tbPrompt = $function:prompt; \
function global:prompt { \
$ok = $?; \
$esc = [string][char]27; $bel = [string][char]7; \
if (-not $ok) { Write-Error 'failed' -ErrorAction Ignore }; \
$text = [string](& $global:__tbPrompt); \
if (-not $text) { $text = 'PS>' }; \
$esc + ']133;A' + $bel + $text + $esc + ']133;B' + $bel \
}";

/// The user's prompt, or Command Prompt's own, between the marks.
fn cmd_prompt(user: Option<OsString>) -> OsString {
    let user = user.filter(|p| !p.is_empty());
    let mut user = user.map_or_else(|| "$P$G".into(), |p| p.to_string_lossy().into_owned());
    // templebash started from one of its own views: the marks are there already.
    if user.contains("]133;B") {
        return user.into();
    }
    // A lone `$` at the end would swallow the mark's `$e`.
    if user.bytes().rev().take_while(|&b| b == b'$').count() % 2 == 1 {
        user.pop();
    }
    format!("{CMD_START}{user}{CMD_INPUT}").into()
}

/// [`inject`] for Command Prompt and PowerShell, which need no files. They mark their prompt and not
/// the start of a command.
///
/// `None` leaves the command alone: another shell, or one told to run something.
pub(crate) fn inject_prompt(command: &ShellCommand) -> Option<ShellCommand> {
    let quiet =
        |a: &OsString| a.eq_ignore_ascii_case("-NoLogo") || a.eq_ignore_ascii_case("-NoProfile");
    let mut out = command.clone();
    match name(command).as_str() {
        "cmd" if command.args.is_empty() => {
            let user = command
                .env
                .iter()
                .rev()
                .find(|(k, _)| k.eq_ignore_ascii_case("PROMPT"))
                .map(|(_, v)| v.clone())
                .or_else(|| std::env::var_os("PROMPT"));
            out.env.push(("PROMPT".into(), cmd_prompt(user)));
        }
        "powershell" | "pwsh" if command.args.iter().all(quiet) => {
            out.args
                .extend(["-NoExit", "-Command", POWERSHELL].map(OsString::from));
        }
        _ => return None,
    }
    Some(out)
}

pub(crate) fn name(command: &ShellCommand) -> String {
    command
        .program
        .file_stem()
        .map(|s| s.to_string_lossy().to_ascii_lowercase())
        .unwrap_or_default()
}

/// A path as a shell reads it: Git's bash takes no backslashes.
fn script_path(path: PathBuf) -> OsString {
    if cfg!(windows) {
        path.to_string_lossy().replace('\\', "/").into()
    } else {
        path.into_os_string()
    }
}

/// The command with prompt marks added, and the folder that must live as long as the shell.
///
/// `None` leaves the command alone: another shell, one that runs a script, or no temporary folder.
/// The view then never reports an empty prompt.
pub(crate) fn inject(command: &ShellCommand) -> Option<(ShellCommand, TempDir)> {
    let interactive = |a: &OsString| a == "-i" || a == "-l" || a == "--login";
    if !command.args.iter().all(interactive) {
        return None;
    }
    let mut out = command.clone();
    let files: &[(&str, &str)] = match name(command).as_str() {
        // `System32\bash.exe` starts WSL, which cannot read a Windows path.
        "bash"
            if !command
                .program
                .to_string_lossy()
                .to_ascii_lowercase()
                .contains("system32") =>
        {
            &[("bashrc", BASHRC)]
        }
        "fish" => &[],
        "zsh" => &[
            (".zshenv", ZSHENV),
            (".zprofile", ZPROFILE),
            (".zshrc", ZSHRC),
        ],
        _ => return None,
    };
    let mut builder = tempfile::Builder::new();
    builder.prefix("templebash-");
    // The shell runs these files, so only their owner may reach them, whatever the umask says.
    #[cfg(unix)]
    builder.permissions(std::os::unix::fs::PermissionsExt::from_mode(0o700));
    let dir = builder.tempdir().ok()?;
    for (file, text) in files {
        fs::write(dir.path().join(file), text).ok()?;
    }
    out.env
        .push(("TB_FACTS".into(), script_path(dir.path().join(facts::FILE))));

    if name(command) == "zsh" {
        let user = command
            .env
            .iter()
            .rev()
            .find(|(k, _)| k == "ZDOTDIR")
            .map(|(_, v)| v.clone())
            .or_else(|| foreign::zdotdir(|name| std::env::var_os(name)))
            .unwrap_or_default();
        out.env.push(("TB_ZDOTDIR".into(), user));
        out.env.push(("ZDOTDIR".into(), dir.path().into()));
    } else if name(command) == "fish" {
        out.args
            .extend(["--init-command", fish::INIT].map(OsString::from));
    } else {
        // Bash ignores `--rcfile` in a login shell, so the startup file does the login part.
        if command.args.iter().any(|a| a != "-i") {
            out.env.push(("TB_LOGIN".into(), "1".into()));
        }
        let rc = script_path(dir.path().join("bashrc"));
        out.args = vec!["--rcfile".into(), rc, "-i".into()];
        // Git for Windows' `/etc/profile` changes to the home folder without this.
        out.env.push(("CHERE_INVOKING".into(), "1".into()));
    }
    Some((out, dir))
}

/// The shell of the bundle installed with the program, if a whole one is.
#[cfg(any(windows, target_os = "macos"))]
fn bundled() -> Option<ShellCommand> {
    crate::bundle::installed()
}

#[cfg(not(any(windows, target_os = "macos")))]
fn bundled() -> Option<ShellCommand> {
    None
}

/// The bundled shell, else the user's: `$SHELL`, as a login shell on macOS like other terminals
/// there.
#[cfg(unix)]
pub(crate) fn system_default() -> ShellCommand {
    if let Some(shell) = bundled() {
        return shell;
    }
    let program = std::env::var_os("SHELL")
        .map(PathBuf::from)
        .filter(|p| p.is_file())
        .unwrap_or_else(|| {
            let bash = PathBuf::from("/bin/bash");
            if bash.is_file() {
                bash
            } else {
                "/bin/sh".into()
            }
        });
    let args = if cfg!(target_os = "macos") {
        vec!["-l".into()]
    } else {
        Vec::new()
    };
    ShellCommand {
        program,
        args,
        env: Vec::new(),
        cwd: None,
    }
}

/// Looks for Git for Windows in the folders its installers and Scoop use, then beside the `git.exe`
/// on the PATH.
#[cfg(windows)]
fn git_bash() -> Option<PathBuf> {
    [
        ("ProgramFiles", r"Git\bin\bash.exe"),
        ("ProgramFiles(x86)", r"Git\bin\bash.exe"),
        ("LOCALAPPDATA", r"Programs\Git\bin\bash.exe"),
        ("SCOOP", r"apps\git\current\bin\bash.exe"),
        ("USERPROFILE", r"scoop\apps\git\current\bin\bash.exe"),
    ]
    .into_iter()
    .filter_map(|(root, rest)| Some(PathBuf::from(std::env::var_os(root)?).join(rest)))
    .find(|p| p.is_file())
    .or_else(|| bash_beside_git(std::env::split_paths(&std::env::var_os("PATH")?)))
}

/// `bin\bash.exe` of the Git for Windows whose `cmd` or `bin` folder is on the PATH.
#[cfg(any(windows, test))]
fn bash_beside_git(path: impl Iterator<Item = PathBuf>) -> Option<PathBuf> {
    let named = |dir: &std::path::Path, name: &str| {
        dir.file_name()
            .is_some_and(|n| n.eq_ignore_ascii_case(name))
    };
    path.filter(|dir| dir.is_absolute() && (named(dir, "cmd") || named(dir, "bin")))
        .filter(|dir| dir.join("git.exe").is_file())
        .find_map(|dir| {
            // `Git\cmd` or `Git\mingw64\bin`.
            dir.ancestors()
                .skip(1)
                .take(2)
                .find(|root| root.join("usr/bin/bash.exe").is_file())
                .map(|root| root.join("bin").join("bash.exe"))
                .filter(|bash| bash.is_file())
        })
}

#[cfg(not(windows))]
pub(crate) fn is_command_prompt() -> bool {
    false
}

#[cfg(windows)]
pub(crate) fn is_command_prompt() -> bool {
    bundled().is_none() && git_bash().is_none()
}

/// The bundled bash, else Git for Windows' if it is installed, else the command prompt.
#[cfg(windows)]
pub(crate) fn system_default() -> ShellCommand {
    if let Some(shell) = bundled() {
        return shell;
    }
    let (program, args) = match git_bash() {
        Some(bash) => (bash, vec!["--login".into(), "-i".into()]),
        None => (
            std::env::var_os("ComSpec").map_or_else(|| "cmd.exe".into(), PathBuf::from),
            Vec::new(),
        ),
    };
    ShellCommand {
        program,
        args,
        env: Vec::new(),
        cwd: None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    // Bug: with a loose umask another user rewrites the startup file before bash reads it.
    #[cfg(unix)]
    #[test]
    fn the_startup_files_are_for_their_owner_only() {
        use std::os::unix::fs::PermissionsExt;
        let bash = ShellCommand {
            program: "/bin/bash".into(),
            args: Vec::new(),
            env: Vec::new(),
            cwd: None,
        };
        let (_, dir) = inject(&bash).unwrap();
        let mode = fs::metadata(dir.path()).unwrap().permissions().mode();
        assert_eq!(mode & 0o777, 0o700);
    }

    // Bug: Linux takes up a folder beside the program and leaves the user's own shell
    // (BR-shell-01).
    #[cfg(target_os = "linux")]
    #[test]
    fn linux_never_takes_a_folder_beside_the_program() {
        let exe = std::env::current_exe().unwrap();
        let dir = exe.parent().unwrap();
        if !dir.ends_with("t.app/Contents/MacOS") {
            // This test again, in this program linked into an app in a temp folder. A link, not
            // a copy: a program that was just written can be too busy to start.
            let temp = tempfile::tempdir_in(dir).unwrap();
            let contents = temp.path().join("t.app/Contents");
            // Where Windows and where macOS would look, the second with all that would make it
            // usable.
            fs::create_dir_all(contents.join("MacOS/sh")).unwrap();
            for file in [
                "bin/bash", "bin/ls", "bin/grep", "bin/sed", "bin/awk", "bin/find",
            ] {
                let file = contents.join("Resources/sh").join(file);
                fs::create_dir_all(file.parent().unwrap()).unwrap();
                std::os::unix::fs::symlink("/bin/bash", file).unwrap();
            }
            let linked = contents.join("MacOS/tests");
            fs::hard_link(&exe, &linked).unwrap();
            let name = "integration::tests::linux_never_takes_a_folder_beside_the_program";
            let out = std::process::Command::new(linked)
                .args(["--exact", name])
                .output()
                .unwrap();
            let shown = String::from_utf8_lossy(&out.stdout);
            assert!(
                out.status.success() && shown.contains("1 passed"),
                "{shown}"
            );
            return;
        }
        let shell = system_default();
        let resources = dir.parent().unwrap().join("Resources");
        assert!(
            !shell.program.starts_with(&resources),
            "{:?}",
            shell.program
        );
        assert!(shell.env.is_empty(), "{:?}", shell.env);
    }

    // Bug: Git installed elsewhere is not found, and the shell has no Linux commands (BR-shell-05).
    #[test]
    fn git_is_found_through_the_path() {
        let root = tempfile::tempdir().unwrap();
        for file in [
            "cmd/git.exe",
            "mingw64/bin/git.exe",
            "bin/bash.exe",
            "usr/bin/bash.exe",
        ] {
            let file = root.path().join(file);
            fs::create_dir_all(file.parent().unwrap()).unwrap();
            fs::write(file, "").unwrap();
        }
        let bash = root.path().join("bin").join("bash.exe");
        for dir in ["cmd", "mingw64/bin"] {
            let path = [root.path().join("empty"), root.path().join(dir)];
            assert_eq!(
                bash_beside_git(path.into_iter()),
                Some(bash.clone()),
                "{dir}"
            );
        }
        assert_eq!(bash_beside_git([root.path().join("usr")].into_iter()), None);
    }

    fn run(program: &str, args: &[&str], env: &[(&str, &str)]) -> ShellCommand {
        ShellCommand {
            program: program.into(),
            args: args.iter().map(OsString::from).collect(),
            env: env.iter().map(|&(k, v)| (k.into(), v.into())).collect(),
            cwd: None,
        }
    }

    // Bugs: the user's prompt is lost; a `$` at its end swallows the mark, which then shows as text.
    #[test]
    fn command_prompt_keeps_the_users_prompt_between_the_marks() {
        let prompt = |user: &str| {
            let out = inject_prompt(&run("cmd.exe", &[], &[("Prompt", user)])).unwrap();
            out.env.last().unwrap().1.to_str().unwrap().to_owned()
        };
        let marked = |user: &str| format!(r"$e]133;A$e\{user}$e]133;B$e\");
        assert_eq!(prompt("$T$_me$G"), marked("$T$_me$G"));
        assert_eq!(prompt(""), marked("$P$G"));
        assert_eq!(prompt("cost$$"), marked("cost$$"));
        assert_eq!(prompt("cost$"), marked("cost"));
        // A view of templebash started from another of its views.
        assert_eq!(prompt(&marked("$G")), marked("$G"));
    }

    // Bug: a shell told to run something gets arguments added, and runs something else or stays.
    #[test]
    fn only_an_interactive_windows_shell_is_changed() {
        let pwsh = inject_prompt(&run("pwsh.exe", &["-nologo"], &[])).unwrap();
        assert_eq!(pwsh.args[..3], ["-nologo", "-NoExit", "-Command"]);
        // A double quote would need escaping on the way through the command line.
        assert!(!pwsh.args[3].to_str().unwrap().contains('"'));
        for command in [
            run("cmd.exe", &["/c", "dir"], &[]),
            run("powershell.exe", &["-File", "a.ps1"], &[]),
            run("wsl.exe", &[], &[]),
        ] {
            assert_eq!(inject_prompt(&command), None);
        }
    }

    // Bug: the wrapper loses the user's prompt function, or the `$?` that it shows.
    #[cfg(windows)]
    #[test]
    fn powershell_keeps_the_users_prompt_and_status() {
        let script = format!(
            "function prompt {{ \"mine $? \" }}; {POWERSHELL}; prompt; \
             Get-Item no-such-file -ErrorAction SilentlyContinue; prompt"
        );
        let output = std::process::Command::new("powershell.exe")
            .args(["-NoProfile", "-NonInteractive", "-Command", &script])
            .output()
            .unwrap();
        let shown = String::from_utf8_lossy(&output.stdout);
        let marked = |text: &str| format!("\x1b]133;A\x07{text}\x1b]133;B\x07");
        assert!(shown.contains(&marked("mine True ")), "{shown:?}");
        assert!(shown.contains(&marked("mine False ")), "{shown:?}");
    }
}
