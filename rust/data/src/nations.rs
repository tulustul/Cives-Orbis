//! Nations and their player colors, embedded from `data/nations.json` (a
//! verbatim copy of the TS source of truth `src/data/nations.json`; re-sync
//! with a plain `cp`). City names are not modeled yet.

use std::collections::HashMap;
use std::sync::LazyLock;

use serde::Deserialize;

/// Shared top-level shape of the data files: `{ "$schema": …, "items": […] }`.
#[derive(Deserialize)]
pub(crate) struct JsonItems<T> {
    pub items: Vec<T>,
}

/// `#rrggbb` hex strings, as authored in the JSON. Kept unparsed so the crate
/// stays free of math/color dependencies; the renderer converts them.
#[derive(Debug, Clone, Deserialize)]
pub struct NationColors {
    pub primary: String,
    pub secondary: String,
}

#[derive(Debug, Clone, Deserialize)]
pub struct Nation {
    pub id: String,
    pub name: String,
    pub colors: NationColors,
}

pub struct Nations {
    items: Vec<Nation>,
    by_id: HashMap<String, usize>,
}

impl Nations {
    pub fn get(&self, id: &str) -> Option<&Nation> {
        self.by_id.get(id).map(|&index| &self.items[index])
    }

    pub fn iter(&self) -> impl Iterator<Item = &Nation> {
        self.items.iter()
    }

    pub fn len(&self) -> usize {
        self.items.len()
    }

    pub fn is_empty(&self) -> bool {
        self.items.is_empty()
    }
}

/// All nations, parsed once from the embedded JSON. Panics on malformed data
/// — the file ships with the build.
pub fn nations() -> &'static Nations {
    static NATIONS: LazyLock<Nations> = LazyLock::new(|| {
        let parsed: JsonItems<Nation> =
            serde_json::from_str(include_str!("../data/nations.json"))
                .expect("invalid data/nations.json");
        let by_id = parsed
            .items
            .iter()
            .enumerate()
            .map(|(index, nation)| (nation.id.clone(), index))
            .collect();
        Nations { items: parsed.items, by_id }
    });
    &NATIONS
}

#[cfg(test)]
mod tests {
    use super::*;

    fn assert_hex_color(color: &str) {
        assert_eq!(color.len(), 7, "bad color {color}");
        assert!(color.starts_with('#'), "bad color {color}");
        assert!(u32::from_str_radix(&color[1..], 16).is_ok(), "bad color {color}");
    }

    #[test]
    fn nations_parse_with_valid_colors() {
        assert_eq!(nations().len(), 21);
        assert!(nations().get("rome").is_some());
        for nation in nations().iter() {
            assert_hex_color(&nation.colors.primary);
            assert_hex_color(&nation.colors.secondary);
        }
    }
}
