//! Pure logic for the fortress sim. No Xous dependencies.

pub mod draw;
pub mod tale;
pub mod tile;
pub mod world;

pub use tile::Tile;
pub use world::{
    build_cost, scroll_origin, Activity, BuildError, Designation, Dwarf, Goal, Job, LoadError, Progress, Resources, Saved, Season,
    World, DAYS_PER_SEASON, GOALS, MAP_H, MAP_W, MAX_DWARVES, RES_CAP, TICKS_PER_DAY,
};
