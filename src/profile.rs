use crate::{i18n::tr, msg};
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Direction {
    Output,
    Input,
}
pub const DIRECTIONS: [Direction; 2] = [Direction::Output, Direction::Input];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Availability {
    Active,
    Disabled,
    Unplugged,
    Missing,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Device {
    pub id: String,
    pub name: String,
    pub description: String,
    pub state: Availability,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Side {
    pub devices: Vec<Device>,
    pub console: Option<String>,
    pub multimedia: Option<String>,
    pub communications: Option<String>,
}

pub type Snapshot = [Side; 2];

impl Side {
    pub fn device(&self, id: &str) -> Option<&Device> {
        self.devices.iter().find(|d| d.id == id)
    }
    pub fn label(&self, id: Option<&str>) -> String {
        match id {
            None => tr("device.no_default").into(),
            Some(id) => self
                .device(id)
                .map_or_else(|| id.to_owned(), |d| d.name.clone()),
        }
    }
    pub fn search(&self, query: &str) -> impl Iterator<Item = &Device> {
        let q = query.trim().to_lowercase();
        self.devices
            .iter()
            .filter(move |d| d.name.to_lowercase().contains(&q) || d.id.to_lowercase().contains(&q))
    }
    pub fn current(&self) -> Target {
        match &self.console {
            Some(id) => Target::Endpoint {
                endpoint_id: id.clone(),
                last_known_name: self.label(Some(id)),
            },
            None => Target::KeepCurrent,
        }
    }
    pub fn compare(&self, target: &Target) -> Decision {
        let Target::Endpoint { endpoint_id, .. } = target else {
            return Decision::Keep;
        };
        match self
            .device(endpoint_id)
            .map_or(Availability::Missing, |d| d.state)
        {
            Availability::Active
                if self.console.as_ref() == Some(endpoint_id)
                    && self.multimedia.as_ref() == Some(endpoint_id) =>
            {
                Decision::Matched
            }
            Availability::Active => Decision::Change,
            state => Decision::Unavailable(state),
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "mode", rename_all = "snake_case")]
pub enum Target {
    #[default]
    KeepCurrent,
    Endpoint {
        endpoint_id: String,
        #[serde(default)]
        last_known_name: String,
    },
}

impl Target {
    pub fn id(&self) -> Option<&str> {
        match self {
            Self::Endpoint { endpoint_id, .. } => Some(endpoint_id),
            Self::KeepCurrent => None,
        }
    }
    pub fn name(&self, side: &Side) -> String {
        match self {
            Self::KeepCurrent => tr("profile.keep").into(),
            Self::Endpoint {
                endpoint_id,
                last_known_name,
            } => side
                .device(endpoint_id)
                .filter(|d| {
                    last_known_name.is_empty() || d.state == Availability::Active && d.name != d.id
                })
                .map(|d| d.name.clone())
                .unwrap_or_else(|| {
                    if last_known_name.is_empty() {
                        endpoint_id.clone()
                    } else {
                        last_known_name.clone()
                    }
                }),
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Profile {
    pub id: String,
    pub name: String,
    #[serde(default)]
    pub icon: String,
    #[serde(default = "included")]
    pub include_in_switcher: bool,
    pub hotkey: Option<String>,
    pub output: Target,
    pub input: Target,
}
fn included() -> bool {
    true
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Decision {
    Keep,
    Matched,
    Unavailable(Availability),
    Change,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Status {
    Unselected,
    Unavailable,
    OutOfSync,
    Applied,
}

impl Profile {
    pub fn duplicate(&self, id: String) -> Self {
        Self {
            id,
            name: msg!("profile.duplicate", name = self.name),
            hotkey: None,
            ..self.clone()
        }
    }
    pub fn update_names(&mut self, snapshot: &Snapshot) -> bool {
        let mut changed = false;
        for (target, side) in [&mut self.output, &mut self.input]
            .into_iter()
            .zip(snapshot)
        {
            if let Target::Endpoint {
                endpoint_id,
                last_known_name,
            } = target
                && let Some(d) = side.device(endpoint_id)
                && d.state == Availability::Active
                && d.name != d.id
                && !d.name.is_empty()
                && d.name != *last_known_name
            {
                last_known_name.clone_from(&d.name);
                changed = true;
            }
        }
        changed
    }
    pub fn targets(&self) -> [&Target; 2] {
        [&self.output, &self.input]
    }
    pub fn plan(&self, snapshot: &Snapshot) -> [Decision; 2] {
        std::array::from_fn(|i| snapshot[i].compare(self.targets()[i]))
    }
}

pub fn status(profile: Option<&Profile>, snapshot: &Snapshot) -> Status {
    let Some(p) = profile else {
        return Status::Unselected;
    };
    let plan = p.plan(snapshot);
    if plan.iter().any(|d| matches!(d, Decision::Unavailable(_))) {
        Status::Unavailable
    } else if plan.contains(&Decision::Change) {
        Status::OutOfSync
    } else {
        Status::Applied
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Order {
    Mru,
    #[default]
    Fixed,
}

#[derive(Debug)]
pub struct Preview {
    pub ids: Vec<String>,
    pub index: usize,
}
impl Preview {
    pub fn start(
        profiles: &[Profile],
        selected: Option<&str>,
        mru: &[String],
        order: Order,
        reverse: bool,
    ) -> Option<Self> {
        let mut ids: Vec<_> = profiles
            .iter()
            .filter(|p| p.include_in_switcher)
            .map(|p| p.id.clone())
            .collect();
        if ids.is_empty() {
            return None;
        }
        if order == Order::Mru {
            ids.sort_by_key(|id| mru.iter().position(|m| m == id).unwrap_or(usize::MAX));
        }
        let found = ids.iter().position(|id| Some(id.as_str()) == selected);
        let mut preview = Self {
            ids,
            index: found.unwrap_or_default(),
        };
        if found.is_some() {
            preview.step(if reverse { -1 } else { 1 })
        }
        Some(preview)
    }
    pub fn vertical(&mut self, down: bool) {
        self.vertical_in(down, 3);
    }
    pub fn vertical_in(&mut self, down: bool, columns: usize) {
        let columns = columns.max(1);
        let row = self.index / columns;
        let rows = self.ids.len().div_ceil(columns);
        let next = if down {
            (row + 1) % rows
        } else {
            (row + rows - 1) % rows
        };
        self.index = (next * columns + self.index % columns).min(self.ids.len() - 1);
    }
    pub fn step(&mut self, delta: isize) {
        self.index = (self.index as isize + delta).rem_euclid(self.ids.len() as isize) as usize;
    }
    pub fn id(&self) -> &str {
        &self.ids[self.index]
    }
}
