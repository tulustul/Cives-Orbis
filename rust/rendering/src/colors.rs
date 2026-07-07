//! Color helpers shared across drawers.

use bevy::prelude::*;

/// A player's `#rrggbb` nation color (see `sim::Player`) as a Bevy color.
pub(crate) fn player_color(hex: &str) -> Color {
    Srgba::hex(hex).map(Color::Srgba).unwrap_or(Color::WHITE)
}
