//! The skill screen (rules/skills.md): what is installed, and how it is removed.

use std::path::Path;

use tb_plugins::skills::{self, Skill, SkillError, SkillPlace};
use tb_plugins::{Tool, agent};

use super::state::{Act, Load, REMOVE_ANSWERS, RowId, Screen, Words, tool_name};
use super::view::{Content, Tone};
use super::{Job, Library};

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SkillChange {
    Remove { name: String, from: SkillPlace },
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
        let ([does, doing, did], name, owners): (_, _, Vec<String>) = match self {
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

    pub(super) fn make(&self) -> Vec<(SkillPlace, Result<(), String>)> {
        let Self::Remove { name, from } = self;
        let results = skills::remove(name, std::slice::from_ref(from));
        let said = |(place, result): (_, Result<(), SkillError>)| {
            (place, result.map_err(|e| e.to_string()))
        };
        results.into_iter().map(said).collect()
    }
}

#[derive(Debug, Default)]
pub(super) struct Skills {
    pub list: Load<Skill>,
    /// Every folder skills are read from, the shared one first.
    places: Vec<SkillPlace>,
}

impl Skills {
    pub fn listed(&mut self, places: Vec<SkillPlace>, list: Vec<Skill>) {
        (self.places, self.list) = (places, Load::Listed(list));
    }

    fn holds(&self, place: &Path, name: &str) -> Option<&Skill> {
        let mut all = self.list.rows().iter();
        all.find(|s| s.name == name && s.place.path == place)
    }
}

impl Library {
    pub(super) fn skill_page(&self, page: &mut Content) {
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
