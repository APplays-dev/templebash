//! The marks for fish, given to it with `--init-command`, which runs after the user's files.

/// fish 4 marks prompts and commands itself, and from 4.3 where the prompt ends, unless its
/// `mark-prompt` feature is off. Only what it leaves out is added. The end of the prompt can only be
/// printed by `fish_prompt`, so the user's is called from one that adds the mark, again each time it
/// is redefined. It prints the lines as fish itself would take them from the user's.
pub(crate) const INIT: &str = r#"
set -l parts (string match -r '^(\d+)\.(\d+)' -- $version)
status test-feature mark-prompt 2>/dev/null
set -l off $status
if test "$parts[2]" -lt 4; or test $off -eq 1
    set -g __tb_marks_all
    set -g __tb_marks_end
else if test "$parts[2]" -eq 4 -a "$parts[3]" -lt 3
    set -g __tb_marks_end
end

if set -q __tb_marks_end
    function __tb_prompt --on-event fish_prompt
        if set -q __tb_marks_all
            printf '\e]7;file://%s\a' (string replace -a '%' '%25' -- $PWD | string replace -ra '[[:cntrl:]]' '')
        end
        functions fish_prompt | string match -q '*__tb_user_prompt*'; and return
        functions -e __tb_user_prompt
        functions -c fish_prompt __tb_user_prompt
        function fish_prompt
            set -l lines (__tb_user_prompt $argv)
            set -q __tb_marks_all; and printf '\e]133;A\a'
            set -q lines[2]; and printf '%s\n' $lines[1..-2]
            printf '%s\e]133;B\a' "$lines[-1]"
        end
    end
end

if set -q __tb_marks_all
    function __tb_running --on-event fish_preexec
        printf '\e]133;C\a'
    end
    function __tb_done --on-event fish_postexec
        printf '\e]133;D;%s\a' $status
    end
end
"#;
