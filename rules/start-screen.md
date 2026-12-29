Rev: 3 | Updated: 2026-12-30

# Start screen, text art, themes (U-03, U-13, U-15, U-17, U-19 to U-22, U-28, U-40 to U-42)

- BR-start-01 The start screen shows only in the first view of a new window, never in splits or new tabs.
- BH-start-02 It scrolls away like normal output and can be turned off.
- BR-start-03 The prompt is always visible with the start screen shown.
- BH-start-04 Text boxes can have no border or any border style, a title in the border, and no background fill.
- BH-start-05 A template has three sizes: wide (100 columns or more), medium (60 to 99) and small (under 60). The view's own width picks the size. (U-41)
- BR-start-06 Every picture is drawn with characters. No solid image appears on the start screen or in Settings.
- BH-start-07 The user can add their own images, SVG included, one or many; each is turned into text art.
- BH-start-08 The library has small, large and full pieces for each theme and a neutral set, and takes its colours from the theme.
- BR-start-09 A piece that does not fit is replaced by its smaller version; it is never cut off.
- BR-start-10 The default start screen of each theme is minimal.
- BH-start-11 Built-in themes: Daylight, Midnight, Organic, Mars, Forest, each with its own default template and art. Midnight is neutral black, with no blue tint.
- NF-start-12 In built-in themes, text colours have a contrast of at least 4.5:1 on the background.
- BR-start-13 Each size keeps its own alignment, layout setting (responsive, maximum width, stacked), and for each piece its own place, width, height, visibility, text and art. Editing one size never changes another size the user has edited; automatic sizes follow the wide one. (U-41)
- BH-start-14 A size the user has not edited is arranged automatically from the wide one. "Reset this size" brings that back, also in a copy of a built-in template, whose medium and small sizes count as edited. ASSUMED 2026-12-30
- BH-start-15 While the window or split changes width, the start screen rearranges live, crossing from one size to another without a restart. This also holds after commands have run, as long as the start screen has not scrolled out of view. (U-42)
- BR-start-16 Rearranging never loses, repeats or reorders command output, and never changes the line being typed. Where a change of height could do that (a program is running, PowerShell, Windows), the start screen keeps its height and may leave out its lowest pieces; under a full-screen program it waits for the next prompt. If it cannot be done safely at all, the start screen stays as it is.
- BH-start-17 There are 12 built-in templates, each arranged by hand for all three sizes. Every built-in theme has a new default among them. (U-40)
- BR-start-18 Templates the user has chosen, copied or edited in an earlier version look the same after the update at the wide size; nothing is lost.
