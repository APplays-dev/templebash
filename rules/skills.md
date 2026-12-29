Rev: 1 | Updated: 2026-12-30

# Skills (U-47)

A skill is a folder with a `SKILL.md`.

- BH-skill-01 `/skills` opens a skills screen in the view it was typed in, under BH-plug-09, BH-plug-10 and BR-plug-11. `/skills <agent>` shows that agent's skills.
- BH-skill-02 It lists the installed skills with name, description, where each is stored and which agents read it.
- BH-skill-03 A skill can be added from a folder on this computer or from a git address. git does the download, not templebash (BR-scope-01).
- BR-skill-04 Before anything is installed the screen shows the source, the description and every file, and says that a skill can contain scripts an agent may run.
- BH-skill-05 The user ticks the agents it is for, or "All agents, also ones installed later". The second stores it in the shared folder `~/.agents/skills` and gives Claude Code its own copy.
- BR-skill-06 The screen names which agents are known to read the shared folder. It promises nothing for the others.
- BR-skill-07 A skill of the same name is never overwritten without asking. Removing asks first and removes only that skill's folder in the places the user confirmed.
- BR-skill-08 Nothing in a skill is run by templebash. Links inside a skill that point outside its folder are refused. ASSUMED 2026-12-30
- BR-skill-09 Every change shows its result for each agent. A failed change is never shown as done and leaves no half-copied skill behind.
