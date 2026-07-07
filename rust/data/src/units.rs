//! Unit definitions, embedded from `data/units.json` (a verbatim copy of the
//! TS source of truth `src/data/units.json`; re-sync with a plain `cp`).
//! Only the fields the Rust port models so far are parsed — serde skips the
//! rest (actions, requirements, …).

use std::collections::HashMap;
use std::sync::LazyLock;

use serde::Deserialize;

use crate::JsonItems;

/// Mirrors `UnitTrait` in the TS `src/shared/data.ts`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum UnitTrait {
    Settler,
    Explorer,
    Worker,
    Military,
    Supply,
    Land,
    Naval,
    Siege,
    Transport,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct UnitDefinition {
    pub id: String,
    pub name: String,
    pub traits: Vec<UnitTrait>,
    pub action_points: u32,
    pub strength: u32,
    pub production_cost: u32,
    pub sight_range: u32,
}

impl UnitDefinition {
    /// Banner selection, mirroring the TS `unitToChannel`: any strength makes
    /// the unit military, otherwise it is a civilian.
    pub fn is_military(&self) -> bool {
        self.strength > 0
    }
}

pub struct UnitDefinitions {
    items: Vec<UnitDefinition>,
    by_id: HashMap<String, usize>,
}

impl UnitDefinitions {
    pub fn get(&self, id: &str) -> Option<&UnitDefinition> {
        self.by_id.get(id).map(|&index| &self.items[index])
    }

    pub fn iter(&self) -> impl Iterator<Item = &UnitDefinition> {
        self.items.iter()
    }
}

/// All unit definitions, parsed once from the embedded JSON. Panics on
/// malformed data — the file ships with the build.
pub fn unit_definitions() -> &'static UnitDefinitions {
    static DEFINITIONS: LazyLock<UnitDefinitions> = LazyLock::new(|| {
        let parsed: JsonItems<UnitDefinition> =
            serde_json::from_str(include_str!("../data/units.json"))
                .expect("invalid data/units.json");
        let by_id = parsed
            .items
            .iter()
            .enumerate()
            .map(|(index, unit)| (unit.id.clone(), index))
            .collect();
        UnitDefinitions { items: parsed.items, by_id }
    });
    &DEFINITIONS
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn settler_definition_parses() {
        let settler = unit_definitions().get("unit_settler").expect("settler missing");
        assert_eq!(settler.name, "Settler");
        assert_eq!(settler.action_points, 2);
        assert_eq!(settler.strength, 0);
        assert_eq!(settler.production_cost, 50);
        assert_eq!(settler.sight_range, 2);
        assert!(settler.traits.contains(&UnitTrait::Settler));
        assert!(settler.traits.contains(&UnitTrait::Land));
        assert!(!settler.is_military());
    }

    #[test]
    fn all_units_parse() {
        assert!(unit_definitions().iter().count() > 5);
        assert!(unit_definitions().get("unit_warrior").is_some_and(UnitDefinition::is_military));
    }
}
