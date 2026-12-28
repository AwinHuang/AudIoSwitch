use super::Config;
use crate::i18n::tr;
use crate::profile::{Availability, DIRECTIONS, Device, Direction, Snapshot, Target};
use anyhow::{Context, Result, ensure};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MissingDevice {
    pub direction: Direction,
    pub id: String,
    pub name: String,
    pub profiles: Vec<String>,
}

impl MissingDevice {
    pub fn candidates<'a>(&self, snapshot: &'a Snapshot) -> Vec<&'a Device> {
        let mut devices: Vec<_> = snapshot[self.direction as usize]
            .devices
            .iter()
            .filter(|d| d.state == Availability::Active && d.id != self.id)
            .collect();
        let name = self.name.to_lowercase();
        devices.sort_by_cached_key(|d| {
            let candidate = d.name.to_lowercase();
            let description = d.description.to_lowercase();
            let rank = if candidate == name {
                0
            } else if !name.is_empty()
                && (candidate.contains(&name)
                    || description.contains(&name)
                    || (!candidate.is_empty() && name.contains(&candidate)))
            {
                1
            } else {
                2
            };
            (rank, candidate)
        });
        devices
    }
}

impl Config {
    pub fn missing_devices(&self, snapshot: &Snapshot) -> Vec<MissingDevice> {
        let mut missing: Vec<MissingDevice> = vec![];
        for (direction, side) in DIRECTIONS.into_iter().zip(snapshot) {
            for p in &self.profiles {
                let t = p.targets()[direction as usize];
                let Some(id) = t.id() else { continue };
                // Disabled and unplugged endpoints still have a known identity.
                if side
                    .device(id)
                    .is_some_and(|d| d.state != Availability::Missing)
                {
                    continue;
                }
                if let Some(item) = missing
                    .iter_mut()
                    .find(|item| item.direction == direction && item.id == id)
                {
                    item.profiles.push(p.name.clone());
                } else {
                    missing.push(MissingDevice {
                        direction,
                        id: id.into(),
                        name: t.name(side),
                        profiles: vec![p.name.clone()],
                    });
                }
            }
        }
        missing
    }

    pub fn remap(
        &mut self,
        item: &MissingDevice,
        replacement: &str,
        snapshot: &Snapshot,
    ) -> Result<()> {
        ensure!(
            self.missing_devices(snapshot).contains(item),
            tr("remap.changed")
        );
        let new = item
            .candidates(snapshot)
            .into_iter()
            .find(|d| d.id == replacement)
            .context(tr("remap.direction"))?;
        let i = item.direction as usize;
        ensure!(
            !self
                .profiles
                .iter()
                .any(|p| p.targets()[1 - i].id() == Some(&item.id)),
            tr("remap.shared")
        );
        if let Some(old) = self.devices.iter().position(|d| d.endpoint_id == item.id) {
            if let Some(existing) = self.devices.iter().find(|d| d.endpoint_id == new.id) {
                ensure!(
                    self.devices[old].icon == existing.icon
                        && self.devices[old].extra == existing.extra,
                    tr("remap.conflict")
                );
                self.devices.remove(old);
            } else {
                self.devices[old].endpoint_id.clone_from(&new.id);
            }
        }
        for p in &mut self.profiles {
            let target = match item.direction {
                Direction::Output => &mut p.output,
                Direction::Input => &mut p.input,
            };
            if target.id() == Some(&item.id) {
                *target = Target::Endpoint {
                    endpoint_id: new.id.clone(),
                    last_known_name: new.name.clone(),
                };
            }
        }
        Ok(())
    }
}
