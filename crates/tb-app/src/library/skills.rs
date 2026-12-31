//! The skill screen (rules/skills.md): what is installed, and a source looked at before any of it
//! is installed.

use std::path::{Path, PathBuf};
use std::sync::Arc;

use tb_plugins::skills::{
    self, Skill, SkillError, SkillPlace, Staged, install, stage_folder, stage_git,
};
use tb_plugins::{Limits, Tool, agent, shown_source};

use super::state::{Act, Busy, Input, Load, REMOVE_ANSWERS, RowId, Screen, Tab, Words, tool_name};
use super::targets::{Targets, tick_box};
use super::view::{Content, Tone};
use super::{Job, Library, Page};
use crate::platform;

const WARNING: &str = "A skill can contain scripts, and an agent that reads the skill may run them. \
    Install only what you trust.";

/// Skills fetched to a temporary folder. The same one is shown and then installed.
#[derive(Debug, Clone)]
pub struct Preview(pub Arc<Staged>);

impl PartialEq for Preview {
    fn eq(&self, other: &Self) -> bool {
        Arc::ptr_eq(&self.0, &other.0)
    }
}

impl Eq for Preview {}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SkillChange {
    Install {
        staged: Preview,
        name: String,
        /// Where to, and whether the user agreed to replace the one that is there (BR-skill-07).
        to: Vec<(SkillPlace, bool)>,
    },
    Remove {
        name: String,
        from: SkillPlace,
    },
}

/// Whose folder it is.
fn owner(place: &SkillPlace) -> String {
    if place.shared {
        "All agents".into()
    } else {
        names(&place.tools)
    }
}

fn names(tools: &[Tool]) -> String {
    let names: Vec<&str> = tools.iter().map(|&tool| tool_name(tool)).collect();
    names.join(", ")
}

impl SkillChange {
    pub(super) fn words(&self) -> Words {
        let ([does, doing, did], name, owners) = match self {
            Self::Install { name, to, .. } => (
                ["add", "Adding", "Added"],
                name,
                to.iter().map(|(place, _)| owner(place)).collect(),
            ),
            Self::Remove { name, from } => (
                ["remove", "Removing", "Removed"],
                name,
                vec![from.path.display().to_string()],
            ),
        };
        Words {
            label: format!("{doing} the skill {name}…"),
            done: format!("{did} the skill {name}."),
            change: format!("{}: {does} skill {name}", owners.join(", ")),
        }
    }

    /// Makes it in one place after the other, until `stopped`.
    pub(super) fn make(&self, stopped: impl Fn() -> bool) -> Vec<(SkillPlace, Result<(), String>)> {
        let results = match self {
            Self::Install { staged, name, to } => {
                let mut results = Vec::new();
                for (place, replace) in to {
                    if stopped() {
                        results.push((place.clone(), Err(SkillError::Cancelled)));
                    } else {
                        let place = std::slice::from_ref(place);
                        results.extend(install(&staged.0, name, place, *replace));
                    }
                }
                results
            }
            Self::Remove { name, from } => skills::remove(name, std::slice::from_ref(from)),
        };
        let said = |(place, result): (_, Result<(), SkillError>)| {
            (place, result.map_err(|e| e.to_string()))
        };
        results.into_iter().map(said).collect()
    }
}

/// Fetches the skills of what the user typed: a folder's full path, or a git address.
pub(super) fn stage(source: &str, limits: &Limits) -> Result<Staged, SkillError> {
    let below_home = source
        .strip_prefix("~/")
        .and_then(|rest| Some(platform::home()?.join(rest)));
    let folder = below_home.unwrap_or_else(|| PathBuf::from(source));
    if folder.is_absolute() {
        stage_folder(&folder)
    } else {
        stage_git(source, limits)
    }
}

#[derive(Debug, Default)]
pub(super) struct Skills {
    pub list: Load<Skill>,
    /// Every folder skills can be put into, the shared one first.
    places: Vec<SkillPlace>,
    /// The folder or address being typed.
    pub source: Input,
}

impl Skills {
    pub fn listed(&mut self, places: Vec<SkillPlace>, list: Vec<Skill>) {
        (self.places, self.list) = (places, Load::Listed(list));
    }

    fn holds(&self, place: &Path, name: &str) -> Option<&Skill> {
        let mut all = self.list.rows().iter();
        all.find(|s| s.name == name && s.place.path == place)
    }

    /// The folders for all agents, also ones installed later: the shared one, and those of the
    /// agents that do not read it.
    fn for_everyone(&self) -> Vec<SkillPlace> {
        let own = |place: &&SkillPlace| {
            let reads_shared = |&tool: &Tool| {
                let skills = agent(tool).skills.here();
                skills.is_some_and(|s| s.reads_shared)
            };
            place.shared || !place.tools.iter().any(reads_shared)
        };
        self.places.iter().filter(own).cloned().collect()
    }
}

/// Which agents a skill is for.
#[derive(Debug)]
pub(super) struct SkillTargets {
    staged: Preview,
    name: String,
    /// All agents, also ones installed later. Then none is ticked by itself.
    everyone: bool,
    agents: Targets,
}

impl SkillTargets {
    pub fn toggle(&mut self, tool: Tool) {
        self.everyone = false;
        self.agents.toggle(tool);
    }

    fn places(&self, skills: &Skills) -> Vec<SkillPlace> {
        if self.everyone {
            return skills.for_everyone();
        }
        // An agent's own folder, or the shared one when that is the only one it reads: a folder
        // linked to the shared one is that one.
        let of = |tool: Tool| {
            let reads = |place: &&SkillPlace| place.tools.contains(&tool);
            let own = skills.places.iter().filter(|p| !p.shared).find(reads);
            own.or_else(|| skills.places.iter().find(reads))
        };
        let chosen: Vec<&SkillPlace> = self.agents.ticked().filter_map(of).collect();
        let picked = |place: &&SkillPlace| chosen.contains(place);
        skills.places.iter().filter(picked).cloned().collect()
    }
}

impl Preview {
    /// The skills of a source that holds several.
    pub(super) fn list(&self, page: &mut Content) {
        page.text(Tone::Head, "Which skill?");
        for (at, skill) in self.0.skills.iter().enumerate() {
            let about = skill.description.clone();
            page.columns(RowId::Choice(at), &*skill.name, about, String::new());
        }
        page.text(Tone::Dim, format!("From: {}", shown_source(&self.0.source)));
    }

    /// All there is to know before it is installed (BR-skill-04).
    pub(super) fn preview(&self, page: &mut Content, name: &str) {
        let Some(skill) = self.0.skills.iter().find(|s| s.name == name) else {
            return;
        };
        page.text(Tone::Head, name);
        page.act(Act::Add, "Choose the agents…");
        page.text(Tone::Dim, format!("From: {}", shown_source(&self.0.source)));
        page.text(Tone::Plain, skill.description.clone());
        page.text(Tone::Bad, WARNING);
        page.text(Tone::Head, format!("Files: {}", skill.files.len()));
        for file in &skill.files {
            let script = if file.script { " · script" } else { "" };
            let line = format!("{} · {} bytes{script}", file.path.display(), file.size);
            page.text(Tone::Dim, line);
        }
    }
}

impl Library {
    /// The field for a skill's source is in front.
    pub(super) fn on_skill_source(&self) -> bool {
        self.page == Page::Skills && self.tab == Tab::Add && self.stack.is_empty()
    }

    pub(super) fn skill_page(&self, page: &mut Content) {
        if self.tab == Tab::Add {
            page.field = Some(("From: ", self.skills.source.0.clone()));
            page.text(
                Tone::Dim,
                "A folder's full path, or a git address (https or ssh). git fetches it. You see \
                 every file before anything is installed.",
            );
            return;
        }
        page.row(RowId::AddServer, "+ Add a skill");
        match &self.skills.list {
            Load::Listed(all) => {
                let mut none = true;
                for place in &self.skills.places {
                    if self.start.is_some_and(|tool| !place.tools.contains(&tool)) {
                        continue;
                    }
                    let mut here = all.iter().filter(|s| s.place == *place).peekable();
                    if here.peek().is_none() {
                        continue;
                    }
                    none = false;
                    page.text(Tone::Head, place.path.display().to_string());
                    page.text(Tone::Dim, readers(place));
                    for skill in here {
                        let id = RowId::Skill(place.path.clone(), skill.name.clone());
                        let about = skill.description.clone();
                        page.columns(id, &*skill.name, about, String::new());
                    }
                }
                if none {
                    page.text(Tone::Dim, "No skill is installed.");
                }
            }
            _ => page.text(Tone::Dim, "Loading the skills…"),
        }
        if self.start.is_none() {
            self.skills_elsewhere(page);
        }
    }

    /// Names the agents whose skills are not kept from here, with where to do it (BR-agent-03).
    fn skills_elsewhere(&self, page: &mut Content) {
        for &tool in &self.agents {
            if let Some(place) = agent(tool).skills.elsewhere() {
                let name = tool_name(tool);
                page.text(Tone::Dim, format!("{name}: skills are managed {place}."));
            }
        }
    }

    pub(super) fn skill_details(&self, page: &mut Content, place: &Path, name: &str) {
        let Some(skill) = self.skills.holds(place, name) else {
            page.text(Tone::Dim, "Listing it again…");
            return;
        };
        page.text(Tone::Head, name);
        page.act(Act::Remove, "Remove…");
        page.text(Tone::Plain, skill.description.clone());
        page.text(Tone::Dim, format!("Stored in: {}", place.display()));
        page.text(Tone::Dim, readers(&skill.place));
    }

    pub(super) fn ask_remove_skill(&mut self, place: &Path, name: String) {
        let Some(skill) = self.skills.holds(place, &name) else {
            return;
        };
        let from = skill.place.clone();
        let question = format!(
            "Remove the skill {name} from {}? {}",
            place.display(),
            readers(&from)
        );
        self.push(Screen::Confirm {
            question,
            job: Job::Skill(SkillChange::Remove { name, from }),
            answers: REMOVE_ANSWERS,
        });
    }

    /// Fetches what is typed, to be looked at.
    pub(super) fn stage(&mut self) {
        let source = self.skills.source.0.trim().to_owned();
        if source.is_empty() {
            return;
        }
        if let Some(note) = self.busy_note() {
            self.note = Some(note);
            return;
        }
        self.busy = Some(Busy::looking("Fetching the skill…", ""));
        self.jobs.push(Job::Stage(source));
    }

    pub(super) fn staged(&mut self, result: Result<Staged, String>) {
        self.busy.take_if(|busy| !busy.is_change());
        self.note = None;
        match result {
            Err(why) => self.push(Screen::Error(why)),
            Ok(staged) => {
                let staged = Preview(Arc::new(staged));
                let only = match staged.0.skills.as_slice() {
                    [only] => Some(only.name.clone()),
                    _ => None,
                };
                self.push(match only {
                    Some(name) => Screen::SkillPreview(staged, name),
                    None => Screen::SkillPick(staged),
                });
            }
        }
    }

    pub(super) fn pick_skill_agents(&mut self, staged: Preview, name: String) {
        let mut agents = Targets::default();
        let can = self.agents.iter().copied();
        agents.offer(
            can.filter(|&tool| agent(tool).skills.here().is_some()),
            self.start,
        );
        self.push(Screen::SkillTargets(SkillTargets {
            staged,
            name,
            everyone: false,
            agents,
        }));
    }

    pub(super) fn tick_everyone(&mut self) {
        if let Some((Screen::SkillTargets(to), _)) = self.stack.last_mut() {
            to.everyone = !to.everyone;
            to.agents.rows.iter_mut().for_each(|row| row.ticked = false);
        }
    }

    pub(super) fn skill_targets_page(&self, page: &mut Content, to: &SkillTargets) {
        page.text(Tone::Head, format!("Add {}: for which agents?", to.name));
        let box_ = tick_box(to.everyone);
        let label = format!("{box_} All agents, also ones installed later");
        page.row(RowId::Everyone, label);
        to.agents.list(page);
        for place in self.skills.for_everyone() {
            let path = place.path.display();
            page.text(
                Tone::Dim,
                if place.shared {
                    format!(
                        "All agents: stored in {path}. {} Whether others read it is not known.",
                        readers(&place)
                    )
                } else {
                    format!("{} gets its own copy in {path}.", names(&place.tools))
                },
            );
        }
        self.skills_elsewhere(page);
    }

    /// Installs the skill for the ticked agents, after a question where one would be replaced.
    pub(super) fn install_skill(&mut self) {
        let Some((Screen::SkillTargets(to), _)) = self.stack.last() else {
            return;
        };
        let places = to.places(&self.skills);
        if places.is_empty() {
            self.note = Some("Tick an agent first, with space.".into());
            return;
        }
        let there = |place: &SkillPlace| self.skills.holds(&place.path, &to.name).is_some();
        let taken: Vec<String> = places
            .iter()
            .filter(|place| there(place))
            .map(|place| place.path.display().to_string())
            .collect();
        let question = format!(
            "There is already a skill named {} in {}. Replace it?",
            to.name,
            taken.join(" and ")
        );
        let job = Job::Skill(SkillChange::Install {
            staged: to.staged.clone(),
            name: to.name.clone(),
            to: places
                .into_iter()
                .map(|place| {
                    let replace = there(&place);
                    (place, replace)
                })
                .collect(),
        });
        if !taken.is_empty() {
            self.push(Screen::Confirm {
                question,
                job,
                answers: ["Keep the old one", "Yes, replace"],
            });
        } else if self.start(job) {
            self.leave_added();
        }
    }

    /// What was being added is on its way: back to the other skills of its source, or to the tab.
    pub(super) fn leave_added(&mut self) {
        let keep = self
            .stack
            .iter()
            .position(|(screen, _)| matches!(screen, Screen::SkillPick(_)));
        self.stack.truncate(keep.map_or(0, |at| at + 1));
        self.fresh();
    }

    pub(super) fn skill_done(&mut self, results: Vec<(SkillPlace, Result<(), String>)>) {
        let Some(busy) = self.busy.take_if(|busy| busy.is_change()) else {
            return;
        };
        let results = results.into_iter();
        let results = results.map(|(place, result)| {
            let name = format!("{} ({})", owner(&place), place.path.display());
            (name, result)
        });
        self.tell(busy, results.collect());
        self.refresh();
    }
}

fn readers(place: &SkillPlace) -> String {
    if place.tools.is_empty() {
        "No installed agent is known to read it.".into()
    } else {
        format!("Known to read it: {}.", names(&place.tools))
    }
}
