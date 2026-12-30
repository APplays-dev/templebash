Rev: 1 | Updated: 2026-12-31

# Suggestions while typing (U-62)

Words: **ghost** = the gray rest of a command after the cursor. **List** = the possible next words. **Popover** = the list in a box at the cursor. **Strip** = the list as a table over the full width, directly below the line.

- BH-sug-01 While the user types at a shell prompt, the rest of the best matching command from history is shown in gray after the cursor. Commands used in this folder in this session come first, then recent and often used ones.
- BH-sug-02 Right or End, with the cursor at the end of the line, takes the whole ghost. Ctrl+Right (Option+Right on macOS) takes its next word. Nothing is ever run by taking it. ASSUMED
- BR-sug-03 There is one ghost at most. When the shell shows its own (fish, zsh-autosuggestions, PSReadLine), or anything else stands after the cursor, templebash draws none.
- BH-sug-04 The list shows what can come next at the cursor: commands, subcommands, options, files and folders, and commands from history. Each line has its kind and a detail: a description, a path, or how often and when it was used.
- BH-sug-05 Down enters the list. In it Up and Down move, Enter or Tab puts the chosen line in, and Esc closes the list until the next command. ASSUMED
- BR-sug-06 As long as nothing is chosen in the list, every key does what it did before: Enter runs the line, Tab is the shell's own completion, Up is the shell's history. ASSUMED
- BH-sug-07 For each size (wide, medium, small) the list is a popover, a strip or off. Default: popover, popover, strip. The ghost has one switch of its own. ASSUMED: the defaults
- BR-sug-08 The list never covers the line being typed. Without room below, it goes above.
- BR-sug-09 No suggestions while a program runs, in a full-screen program, on a second line of a command, after a paste of several lines, while the `/` menu is open, or when the shell does not say where its prompt ends.
- BR-sug-10 Typing never waits for suggestions. History, programs and folders are read off the main thread; a late answer for an older line is dropped.
- BR-sug-11 History is only read. templebash writes no history to disk and sends none anywhere. A line that starts with a space is not remembered.
- BR-sug-12 Text from history, file names and programs is shown without control characters, and a suggestion that holds one is not offered.
- BR-sug-13 Suggestions are real time: every key updates them, without a waiting time. With 50,000 history lines the new ghost and list are ready within 30 ms of the shell showing the key. While the typed letters still match the ghost, it only gets shorter and never flickers. (U-65)
- BH-sug-14 A command that was just run is suggested at once, in every view. A program that was just installed is suggested within 5 seconds, without a restart. (U-65)
