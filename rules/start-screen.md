Rev: 6 | Updated: 2026-12-31

# Start screen, text art, themes (U-03, U-13, U-15, U-17, U-19 to U-22, U-28, U-40 to U-42, U-57, U-60)

- BR-start-01 The start screen shows only in the first view of a new window, never in splits or new tabs.
- BH-start-02 It scrolls away like normal output and can be turned off.
- BR-start-03 The prompt is always visible with the start screen shown.
- BH-start-04 Text boxes can have no border or any border style, a title in the border, and no background fill.
- BH-start-05 A template has three sizes: wide (100 columns or more), medium (60 to 99) and small (under 60). The view's own width picks the size. (U-41)
- BR-start-06 Every picture is drawn with characters. No solid image appears on the start screen or in Settings.
- BH-start-07 The user can add their own images, SVG included, one or many; each is turned into text art.
- BH-start-08 The library has small, large and full pieces for each theme and a neutral set, and takes its colours from the theme.
- BR-start-09 A piece that does not fit is replaced by its smaller version; it is never cut off, except where the user crops it (BR-start-20).
- BR-start-10 The default start screen of each theme is minimal.
- BH-start-11 Built-in themes: Daylight, Midnight, Organic, Mars, Forest, Ocean, Dusk, Blossom, each with its own default template and art, and colours that are easy to tell from the others. Midnight is neutral black, with no blue tint. (U-60)
- NF-start-12 In built-in themes, text colours have a contrast of at least 4.5:1 on the background.
- BR-start-13 Each size keeps its own alignment, layout setting (responsive, maximum width, stacked), and for each piece its own place, width, height, visibility, text and art. Editing one size never changes another size the user has edited; automatic sizes follow the wide one. (U-41)
- BH-start-14 A size the user has not edited is arranged automatically from the wide one. "Reset this size" brings that back, also in a copy of a built-in template, whose medium and small sizes count as edited. ASSUMED 2026-12-30
- BH-start-15 While the window or split changes width, the start screen rearranges live, crossing from one size to another without a restart. This also holds after commands have run, as long as the start screen has not scrolled out of view. (U-42)
- BR-start-16 Rearranging never loses, repeats or reorders command output, and never changes the line being typed. Where a change of height could do that (a program is running, PowerShell, Windows), the start screen keeps its height and may leave out its lowest pieces; under a full-screen program it waits for the next prompt. If it cannot be done safely at all, the start screen stays as it is.
- BH-start-17 There are 19 built-in templates, each arranged by hand for all three sizes. Three of them show the big text art: Big temple, Moon valley, Big wordmark. Four are filled (BH-start-26). (U-40, U-57, U-66)
- BR-start-18 Templates the user has chosen, copied or edited in an earlier version look the same after the update at the wide size; nothing is lost. The built-in templates themselves moved to the left edge (BR-start-19).
- BR-start-19 A start screen stands at the left edge by default, and every built-in template stays there in a window of any width: the text art first, the boxes beside or under it. Only Art right and Art below put the text first, as their names say. The user can put a start screen in the middle or spread it out instead. (U-57)
- BR-start-20 Each side of a picture can be cropped, by dragging on the canvas, with the keyboard or with numbers. At least one cell stays. A smaller version of the same picture shows the same part; another picture that stands in for it is shown whole. (U-57)
- BR-start-21 Text art can move. It plays only with motion on (the switch in Layout, and the system's wish for less motion), and only while it can be seen. A frame never moves a row, the cursor, the selection or the line being typed. (U-57)
- BH-start-22 Text art can be searched by words and filtered by kind, size and theme, on the Text art page and in the list in Layout. (U-57)
- BH-start-23 The library has at least seven moving pieces, each in a large and a small size, and three minimal ones of at most 20 by 8 cells. (U-57, U-60)
- BH-start-24 A picture can be given any size, from 8 by 3 cells up to the limits of a piece, by dragging its edges and corners, with the keyboard or with numbers. The picture is drawn again for each cell of the drag, while dragging. Corners keep the proportions, Shift lets go of them. "Original size" goes back. A picture whose size the user never changed looks exactly as before. (U-66)
- BH-start-25 Cropping has grips on all four edges and four corners, shows the part that is cut off dimmed, and changes live. Crop and size work together: after a resize the same part of the picture is shown. (U-66)
- BH-start-26 Four built-in templates fill a wide window: large art and at least four boxes, with little empty space. Each is arranged by hand for all three sizes and stands at the left edge. The default of each theme stays minimal (BR-start-10). (U-66) ASSUMED: four
- BR-start-27 The original of a picture the user adds is kept in templebash's own folder, at most 1024 pixels wide or high, so that a new size is made from it and stays sharp. It never leaves the computer and is deleted when the picture is removed from the library. Pictures added before this are resized from their characters. (U-66)
- BH-start-28 At least ten built-in pictures have a master drawing of about 160 columns, so that they stay detailed when made larger or cropped. (U-66) ASSUMED: ten
