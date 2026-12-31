Rev: 3 | Updated: 2027-01-01

# Terminal window (U-02, U-16, U-17, U-23, U-25, U-27)

- BH-term-01 Everything except Settings and the right-click menu is drawn as text on the character grid, with thin borders and no app-like widgets.
- BH-term-02 The top bar shows only tab names. The bottom bar shows only the current folder and `/ commands`.
- BR-term-03 A tab can be split right and down, repeatedly. Each view has its own shell; closing one leaves the others running.
- BH-term-04 Dragging a divider resizes both sides. A view never gets smaller than 20 columns by 4 rows. ASSUMED 2026-12-28
- BH-term-05 Divider and border styles: single, double, rounded, heavy, dashed, none.
- BR-term-06 When the shell in a view exits, that view closes; when the last view closes, the window closes. ASSUMED 2026-12-28
- BR-term-07 Closing a view that is running a program asks first. ASSUMED 2026-12-28
- BH-term-08 The cursor's shape, blink, colour and movement animation can be chosen. Animation is off when the system asks for reduced motion.
- BH-term-09 `/` typed first on an empty prompt opens the command menu. If the text goes on as a real path (`/usr/bin/ls`), it goes to the shell unchanged.
- BR-term-10 `/` never opens the menu while a program such as vim is running.
- BH-term-11 Right-click, double-click on empty space, long press on touch, or Shift+F10 opens the menu: copy, paste, new window, new tab, splits, close, commands, theme, plugins, settings.
- BH-term-12 Double-click on a word selects it.
- BR-term-13 If a running program uses the mouse, clicks go to the program; Shift+right-click opens the templebash menu. ASSUMED 2026-12-28
- BR-term-14 Pasting several lines into a shell without paste protection asks first. ASSUMED 2026-12-28
- BH-term-15 Window transparency and blur are options. "Keep text readable" is on by default and limits how see-through the window gets. Blur appears only where the system supports it.
- BH-term-16 `clear` and Ctrl+L keep the start screen and clear what is below it, also what has scrolled away. A setting, on by default, chooses between this and a blank screen. A program that clears the screen for its own drawing is not touched. (U-61)
- BH-term-17 Ctrl+Backspace deletes the previous word in bash, zsh and fish. (U-61)
- BH-term-18 The cursor has one effect at a time: None, Sweep, Fire, Ice or Forest. Sweep stretches the cursor smoothly from its old place to the new one, also to another line. Fire leaves flames and embers, Ice leaves frost and falling crystals, Forest grows small leaves and vines that wither. Default: Sweep. (U-65) ASSUMED: the default
- BR-term-19 An effect never hides text for longer than a moment: it is see-through over letters and gone within 1.5 seconds after the cursor stops. A cursor at rest draws no new frames for its effect. Effects follow the speed setting, and are off with reduced motion. (U-65)
- BH-term-20 Everything that can scroll has the same scrollbar in the theme's colours: every view, also in a split, the plugin, MCP and skill screens, Settings and menus. It shows the place, and can be dragged and clicked. (U-87)
- BR-term-21 A scrollbar never covers text and never changes the number of columns. There is none where nothing can scroll, and none in a view while a full-screen program is in front. (U-87)
- BH-term-22 The wheel and the touchpad scroll at the speed chosen in Settings, the same in views, menus, Settings and the plugin screens. (U-87)
