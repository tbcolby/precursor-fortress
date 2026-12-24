//! What lives down there, and water that finds a way in.

use crate::path::step;
use crate::world::{xyz, World, STAT_MAX};
use crate::{Activity, Errand, Tile};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Kind {
    /// Glows, and comes to look at people.
    Moth,
    /// Lives in and by the water.
    Newt,
    /// Big and slow, with a garden on its back. Eats mushrooms.
    Mossback,
    /// Wants to be left alone, and bites.
    Hookjaw,
}

impl Kind {
    pub fn name(self) -> &'static str {
        match self {
            Kind::Moth => "lantern moth",
            Kind::Newt => "blind newt",
            Kind::Mossback => "mossback",
            Kind::Hookjaw => "hookjaw",
        }
    }

    /// What you see when you look at one.
    pub fn about(self) -> &'static str {
        match self {
            Kind::Moth => "It glows a little and follows people about.",
            Kind::Newt => "White, wet and in no hurry.",
            Kind::Mossback => "As big as a cart, with a garden on its back. It eats mushrooms.",
            Kind::Hookjaw => "It bites whoever comes close. Then it wants to be left alone.",
        }
    }

    pub fn lives_on(self, t: Tile) -> bool {
        match self {
            Kind::Moth => matches!(t, Tile::Cave | Tile::Road),
            Kind::Newt => t == Tile::Water,
            Kind::Mossback | Kind::Hookjaw => t == Tile::Cave,
        }
    }

    fn goes_on(self, t: Tile) -> bool {
        match self {
            // Anywhere people go, and over water.
            Kind::Moth => t.walkable() || matches!(t, Tile::Water | Tile::Fungus),
            Kind::Newt => matches!(t, Tile::Water | Tile::Cave),
            Kind::Mossback | Kind::Hookjaw => matches!(t, Tile::Cave | Tile::Road),
        }
    }

    /// Turns of the clock between two steps.
    fn pace(self) -> u32 {
        match self {
            Kind::Moth => 2,
            Kind::Newt => 5,
            Kind::Mossback => 9,
            Kind::Hookjaw => 1,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Creature {
    pub kind: Kind,
    pub at: u16,
    /// Turns until it takes an interest again.
    #[serde(default)]
    pub calm: u8,
    /// Its name, if somebody gave it one: 1 and up, a place in [`PETS`](crate::mind::PETS).
    #[serde(default)]
    pub pet: u8,
}

impl Creature {
    pub fn new(kind: Kind, at: usize) -> Self { Self { kind, at: at as u16, calm: 0, pet: 0 } }
}

/// Water standing where it doesn't belong.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Wet {
    pub at: u16,
    /// Turns until it has dried.
    pub left: u8,
}

/// Most cells a flood covers.
pub const MAX_WET: usize = 48;
/// A bite never takes the last of anybody's health.
const BITE: u8 = 15;
const BITE_LEAVES: u8 = 25;

/// Steps between two cells of one level, or `None` on different ones.
pub fn apart(a: usize, b: usize) -> Option<usize> {
    let ((ax, ay, az), (bx, by, bz)) = (xyz(a), xyz(b));
    (az == bz).then(|| ax.abs_diff(bx) + ay.abs_diff(by))
}

impl World {
    pub fn creature_at(&self, i: usize) -> Option<&Creature> { self.creatures.iter().find(|c| c.at as usize == i) }

    /// Everything that lives where somebody has been, takes its turn.
    pub(crate) fn move_creatures(&mut self) {
        for n in 0..self.creatures.len() {
            let c = self.creatures[n];
            let at = c.at as usize;
            if !self.is_known(at) {
                continue;
            }
            self.creatures[n].calm = c.calm.saturating_sub(1);
            if self.tick % c.kind.pace() != 0 {
                continue;
            }
            match c.kind {
                Kind::Hookjaw => {
                    if c.calm > 0 {
                        if self.below(3) == 0 {
                            self.stroll(n);
                        }
                        continue;
                    }
                    let near = self.nearest_dwarf(at, 5);
                    match near {
                        Some((i, 0 | 1)) => self.bite(n, i),
                        Some((i, _)) => self.go_towards(n, self.dwarves[i].at()),
                        None if self.below(4) == 0 => self.stroll(n),
                        None => {}
                    }
                }
                Kind::Moth => match self.nearest_dwarf(at, 7) {
                    Some((i, far)) if far > 2 && self.below(3) > 0 => self.go_towards(n, self.dwarves[i].at()),
                    _ => self.stroll(n),
                },
                Kind::Mossback => {
                    self.stroll(n);
                    let here = self.creatures[n].at as usize;
                    let food = b"wens".iter().filter_map(|w| step(here, *w)).find(|&i| self.tile(i) == Tile::Fungus);
                    if let Some(i) = food.filter(|_| self.below(6) == 0) {
                        self.put(i, Tile::Cave);
                    }
                }
                Kind::Newt => self.stroll(n),
            }
        }
    }

    fn nearest_dwarf(&self, at: usize, within: usize) -> Option<(usize, usize)> {
        let all = self.dwarves.iter().enumerate().filter_map(|(i, d)| Some((i, apart(at, d.at())?)));
        all.filter(|p| p.1 <= within).min_by_key(|p| p.1)
    }

    fn may_go(&self, n: usize, to: usize) -> bool {
        self.creatures[n].kind.goes_on(self.tile(to)) && self.is_known(to) && !self.creatures.iter().any(|c| c.at as usize == to)
    }

    fn stroll(&mut self, n: usize) {
        let way = b"wens"[self.below(4) as usize];
        if let Some(to) = step(self.creatures[n].at as usize, way).filter(|&to| self.may_go(n, to)) {
            self.creatures[n].at = to as u16;
        }
    }

    fn go_towards(&mut self, n: usize, goal: usize) {
        let at = self.creatures[n].at as usize;
        let best = b"wens"
            .iter()
            .filter_map(|w| step(at, *w))
            .filter(|&to| self.may_go(n, to) && !(self.creatures[n].kind == Kind::Hookjaw && to == goal))
            .min_by_key(|&to| apart(to, goal));
        if let Some(to) = best.filter(|&to| apart(to, goal) < apart(at, goal)) {
            self.creatures[n].at = to as u16;
        }
    }

    fn bite(&mut self, n: usize, i: usize) {
        self.creatures[n].calm = 90;
        let d = &mut self.dwarves[i];
        if d.health > BITE_LEAVES {
            d.health = d.health.saturating_sub(BITE).max(BITE_LEAVES);
        }
        d.happiness = d.happiness.saturating_sub(15);
        d.activity = Activity::Working;
        d.errand = Errand::Flee(20);
        d.route.clear();
        let (name, z) = (d.name(), d.z as usize);
        self.add_message(&format!("A hookjaw bit {name} on level {z}!"));
        if self.first(crate::world::Found::Bitten) {
            self.write_down(format!("Something with a hooked jaw came out of the dark on level {z} and bit {name}. It has a name now: hookjaw."));
        }
        self.witness_bite(i, z as u8);
    }

    // ---- water ----

    pub fn is_wet(&self, i: usize) -> bool { self.wet.iter().any(|w| w.at as usize == i) }

    /// The wall between a lake and `at` is gone.
    pub(crate) fn let_water_in(&mut self, at: usize) {
        self.flood = (10 + self.below(16) as u8).min(MAX_WET as u8);
        self.wet_one(at);
        self.witness_flood(at);
    }

    fn wet_one(&mut self, at: usize) {
        if self.wet.len() < MAX_WET && !self.is_wet(at) {
            let left = 120 + self.below(100) as u8;
            self.wet.push(Wet { at: at as u16, left });
        }
        for d in self.dwarves.iter_mut().filter(|d| d.at() == at) {
            d.happiness = d.happiness.saturating_sub(6);
        }
    }

    /// Water creeps on by one cell a turn while there is any left, and dries again later.
    pub(crate) fn move_water(&mut self) {
        if self.flood > 0 {
            self.flood -= 1;
            // Down the stairs first, then along the floor.
            let dry = |w: &World, from: usize, way: u8| {
                step(from, way).filter(|&to| {
                    let down = way != b'd' || (w.tile(from) == Tile::Stairs && w.tile(to) == Tile::Stairs);
                    down && w.tile(to).walkable() && !w.is_wet(to)
                })
            };
            let next = b"dwens".iter().find_map(|way| self.wet.iter().find_map(|x| dry(self, x.at as usize, *way)));
            match next {
                Some(to) => self.wet_one(to),
                None => self.flood = 0,
            }
        }
        for w in &mut self.wet {
            w.left = w.left.saturating_sub(1);
        }
        self.wet.retain(|w| w.left > 0);
    }

    /// Mushrooms come back each spring, never so that they stop up a passage.
    pub(crate) fn grow_fungus(&mut self) {
        for i in crate::world::LEVEL..crate::world::CELLS {
            if self.tile(i) == Tile::Cave && self.is_known(i) && crate::deep::roomy(self.cells(), i) && self.below(9) == 0 {
                let taken = self.who(i).is_some() || self.creature_at(i).is_some() || self.foe_at(i).is_some() || self.heap_at(i).is_some() || self.is_order(i);
                if !taken {
                    self.put(i, Tile::Fungus);
                }
            }
        }
    }

    /// Get well slowly: used by whoever was bitten and by the hungry who have eaten.
    pub(crate) fn heal(&mut self, i: usize) {
        let d = &mut self.dwarves[i];
        if d.hunger < 80 && d.chill < 100 && d.health < STAT_MAX {
            d.health += 1;
        }
    }
}
