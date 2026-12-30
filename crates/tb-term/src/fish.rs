//! What fish runs after the user's files, by `--init-command`: the marks, and what it tells about
//! itself.

/// fish 4 marks prompts and commands itself, and from 4.3 where the prompt ends, unless its
/// `mark-prompt` feature is off. Only what it leaves out is added. The end of the prompt can only be
/// printed by `fish_prompt`, so the user's is called from one that adds the mark, again each time it
/// is redefined. It prints the lines as fish itself would take them from the user's.
pub(crate) const INIT: &str = r#"
set -g __tb_facts $TB_FACTS
set -e TB_FACTS

# What `View::shell_facts` reads, once.
function __tb_tell --on-event fish_prompt
    functions -e __tb_tell
    set -l file
    set -l session fish
    set -q fish_history; and set session "$fish_history"
    test "$session" = default; and set session fish
    if test -n "$session"; and not set -q fish_private_mode
        set -l data $HOME/.local/share
        test -n "$XDG_DATA_HOME"; and set data $XDG_DATA_HOME
        set file $data/fish/{$session}_history
    end
    set -l ghost 1
    test "$fish_autosuggestion_enabled" = 0; and set ghost 0
    begin
        printf '%s\0' "$file" $ghost
        # An alias is a function whose description says what it stands for.
        for name in (functions -n | string split ', ')
            set -l details (functions -Dv -- $name)
            set -l value (string replace -rf -- '^alias '(string escape --style=regex -- $name)'[ =]' '' "$details[5]")
            and printf '%s\0' $name $value
        end
        printf '\001\0'
    end >$__tb_facts
end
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
