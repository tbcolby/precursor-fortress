//! Work that runs itself: goods that lie where they were made until somebody carries them, workshops
//! that make things of things, what should always be in the stores, and what people do first.

use crate::path::step;
use crate::winter::MEAL;
use crate::world::{gain, spend, CELLS, LEVEL, SKILL_MAX};
use crate::{Activity, Errand, Job, Progress, Resources, Season, Tile, World};
use serde::{Deserialize, Serialize};

/// Everything that can be carried and stored. The numbers are in the saves, so new ones go to the end.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(try_from = "u8", into = "u8")]
pub enum Good {
    Stone = 0,
    Wood,
    Food,
    Drinks,
    Ore,
    Metal,
    Gems,
    Picks,
    Trinkets,
    // Since 0.6.
    Cloth,
    Coats,
    // Since 0.7.
    Spears,
}

impl Good {
    pub const ALL: [Good; 12] = [
        Good::Stone,
        Good::Wood,
        Good::Food,
        Good::Drinks,
        Good::Ore,
        Good::Metal,
        Good::Gems,
        Good::Picks,
        Good::Trinkets,
        Good::Cloth,
        Good::Coats,
        Good::Spears,
    ];

    /// `1 trinket`, `3 ore`, `1 bright stone`
    pub fn amount(self, n: u32) -> String {
        format!("{n} {}", self.name_for(n))
    }

    /// `trinket` for one, `trinkets` for any other number.
    pub fn name_for(self, n: u32) -> &'static str {
        let name = self.name();
        let one = n == 1 && matches!(self, Good::Gems | Good::Picks | Good::Trinkets | Good::Drinks | Good::Coats | Good::Spears);
        if one { name.trim_end_matches('s') } else { name }
    }

    pub fn name(self) -> &'static str {
        match self {
            Good::Stone => "stone",
            Good::Wood => "wood",
            Good::Food => "food",
            Good::Drinks => "drinks",
            Good::Ore => "ore",
            Good::Metal => "metal",
            Good::Gems => "bright stones",
            Good::Picks => "good picks",
            Good::Trinkets => "trinkets",
            Good::Cloth => "cloth",
            Good::Coats => "coats",
            Good::Spears => "spears",
        }
    }
}

impl TryFrom<u8> for Good {
    type Error = &'static str;
    fn try_from(n: u8) -> Result<Good, &'static str> { Good::ALL.get(n as usize).copied().ok_or("no such good") }
}

impl From<Good> for u8 {
    fn from(g: Good) -> u8 { g as u8 }
}

impl Resources {
    pub fn get(&self, g: Good) -> u32 {
        let mut r = *self;
        *r.slot(g)
    }

    pub fn slot(&mut self, g: Good) -> &mut u32 {
        match g {
            Good::Stone => &mut self.stone,
            Good::Wood => &mut self.wood,
            Good::Food => &mut self.food,
            Good::Drinks => &mut self.drinks,
            Good::Ore => &mut self.ore,
            Good::Metal => &mut self.metal,
            Good::Gems => &mut self.gems,
            Good::Picks => &mut self.picks,
            Good::Trinkets => &mut self.trinkets,
            Good::Cloth => &mut self.cloth,
            Good::Coats => &mut self.coats,
            Good::Spears => &mut self.spears,
        }
    }
}

/// Something lying on the ground. In a save it is three small numbers.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(try_from = "[u16; 3]", into = "[u16; 3]")]
pub struct Heap {
    pub at: u16,
    pub good: Good,
    pub n: u16,
}

impl TryFrom<[u16; 3]> for Heap {
    type Error = &'static str;
    fn try_from(v: [u16; 3]) -> Result<Heap, &'static str> { Ok(Heap { at: v[0], good: Good::try_from(v[1].min(255) as u8)?, n: v[2] }) }
}

impl From<Heap> for [u16; 3] {
    fn from(h: Heap) -> Self { [h.at, h.good as u16, h.n] }
}

/// What somebody has on their back.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Load {
    pub good: Good,
    pub n: u8,
}

/// More than this nobody carries at once.
pub const CARRY: u8 = 10;
/// More places than this never have something lying on them; it is added to the nearest instead.
pub const MAX_HEAPS: usize = 300;

/// A thing that is made of other things.
#[derive(Debug, PartialEq, Eq)]
pub struct Recipe {
    pub makes: (Good, u8),
    pub needs: &'static [(Good, u32)],
    pub at: Tile,
    /// Strokes of work, without skill.
    pub work: u8,
    /// What somebody at it is doing.
    pub doing: &'static str,
}

/// Where a recipe stands is its number in the saves, so new ones go to the end.
pub const RECIPES: [Recipe; 6] = [
    Recipe { makes: (Good::Metal, 2), needs: &[(Good::Ore, 3)], at: Tile::Furnace, work: 5, doing: "Smelting ore" },
    Recipe { makes: (Good::Drinks, 8), needs: &[(Good::Food, 5)], at: Tile::Still, work: 5, doing: "Brewing" },
    Recipe { makes: (Good::Picks, 1), needs: &[(Good::Metal, 3), (Good::Wood, 1)], at: Tile::Anvil, work: 12, doing: "Forging a pick" },
    Recipe { makes: (Good::Trinkets, 1), needs: &[(Good::Gems, 1), (Good::Metal, 1)], at: Tile::Bench, work: 14, doing: "Making a trinket" },
    Recipe { makes: (Good::Coats, 1), needs: &[(Good::Cloth, 2)], at: Tile::Bench, work: 10, doing: "Sewing a coat" },
    Recipe { makes: (Good::Spears, 1), needs: &[(Good::Metal, 2), (Good::Wood, 1)], at: Tile::Anvil, work: 10, doing: "Forging a spear" },
];

/// What there should always be in the stores: what, how much more or less with one key, and how
/// much in a new fortress.
pub const KEEP: [(Good, u16, u16); 8] = [
    (Good::Food, 20, 60),
    (Good::Drinks, 5, 20),
    (Good::Wood, 10, 40),
    (Good::Metal, 5, 10),
    (Good::Picks, 1, 2),
    (Good::Trinkets, 1, 2),
    (Good::Coats, 1, 2),
    (Good::Spears, 1, 1),
];

/// The kinds of work there are, for whoever has nothing else to do. Numbers in the saves.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Labor {
    Carry = 0,
    Make,
    Farm,
    Wood,
    Dig,
    /// Since 0.7: traps, and for guards spears and practice.
    Watch,
}

pub const LABORS: [Labor; 6] = [Labor::Carry, Labor::Make, Labor::Farm, Labor::Wood, Labor::Dig, Labor::Watch];

impl Labor {
    pub fn text(self) -> &'static str {
        match self {
            Labor::Carry => "Carry things to the stores",
            Labor::Make => "Make what is missing",
            Labor::Farm => "Farm, if food is short",
            Labor::Wood => "Cut wood, if wood is short",
            Labor::Dig => "Dig what is marked",
            Labor::Watch => "Set sprung traps again",
        }
    }
}

impl Job {
    /// The work that comes before all other for them.
    pub fn labor(self) -> Option<Labor> {
        match self {
            Job::Mining => Some(Labor::Dig),
            Job::Farming => Some(Labor::Farm),
            Job::Woodcutting => Some(Labor::Wood),
            Job::Crafting => Some(Labor::Make),
            Job::Hauling => Some(Labor::Carry),
            Job::Guarding => Some(Labor::Watch),
            Job::Idle | Job::Helping => None,
        }
    }
}

/// What came of asking for something to be made.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Asked {
    Yes,
    /// There is no such workshop.
    Where(Tile),
    /// Something it is made of is missing.
    OutOf(Good),
}

/// Everything about work that is the same for the whole fortress.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Plan {
    /// Numbers of [`LABORS`], the most important first.
    pub first: Vec<u8>,
    /// As in [`KEEP`].
    pub keep: Vec<u16>,
    /// Batches somebody asked for, on top of that, for each recipe.
    pub asked: Vec<u8>,
}

impl Default for Plan {
    fn default() -> Self { Plan { first: vec![Labor::Farm as u8, Labor::Make as u8, Labor::Carry as u8, Labor::Wood as u8, Labor::Dig as u8, Labor::Watch as u8], keep: KEEP.iter().map(|k| k.2).collect(), asked: vec![0; RECIPES.len()] } }
}

impl Plan {
    /// From a save: what a later release added gets its usual value, and nonsense is left out.
    pub(crate) fn mended(mut self) -> Plan {
        let usual = Plan::default();
        let n = LABORS.len() as u8;
        let mut first: Vec<u8> = Vec::new();
        for l in self.first.iter().chain(&usual.first).filter(|l| **l < n) {
            if !first.contains(l) {
                first.push(*l);
            }
        }
        self.first = first;
        self.keep.truncate(KEEP.len());
        self.keep.extend(&usual.keep[self.keep.len()..]);
        self.asked.resize(RECIPES.len(), 0);
        self
    }

    /// Move a kind of work up or down in the order. Returns where it is now.
    pub fn shift(&mut self, k: usize, up: bool) -> usize {
        let to = if up { k.saturating_sub(1) } else { (k + 1).min(self.first.len() - 1) };
        self.first.swap(k, to);
        to
    }

    /// Keep more or less of something, by one step.
    pub fn more(&mut self, k: usize, up: bool) {
        let by = KEEP[k].1;
        self.keep[k] = if up { (self.keep[k] + by).min(990) } else { self.keep[k].saturating_sub(by) };
    }
}

impl World {
    // ---- goods on the ground ----

    /// Put something down. Nothing is ever lost: where there is no room for another heap it goes
    /// to one that is there.
    pub(crate) fn leave(&mut self, at: usize, good: Good, n: u32) {
        if n == 0 {
            return;
        }
        let here = self.heaps.iter().position(|h| h.at as usize == at && h.good == good);
        let full = self.heaps.len() >= MAX_HEAPS;
        let any = || self.heaps.iter().enumerate().filter(|(_, h)| h.good == good).min_by_key(|(_, h)| (h.at as usize).abs_diff(at)).map(|p| p.0);
        match here.or_else(|| if full { any() } else { None }) {
            Some(k) => self.heaps[k].n = self.heaps[k].n.saturating_add(n.min(60_000) as u16),
            None if full => gain(self.resources.slot(good), n),
            None => self.heaps.push(Heap { at: at as u16, good, n: n.min(60_000) as u16 }),
        }
    }

    pub fn heap_at(&self, i: usize) -> Option<&Heap> { self.heaps.iter().find(|h| h.at as usize == i) }

    /// How much of something lies about.
    pub fn lying(&self, good: Good) -> u32 { self.heaps.iter().filter(|h| h.good == good).map(|h| h.n as u32).sum() }

    /// All of it: in the stores, on the ground and on somebody's back.
    pub fn all_of(&self, good: Good) -> u32 {
        let carried: u32 = self.dwarves.iter().filter_map(|d| d.load).filter(|l| l.good == good).map(|l| l.n as u32).sum();
        self.resources.get(good) + self.lying(good) + carried
    }

    /// Something was built where things lay. They are put aside, or into the stores if there is no
    /// room beside it.
    pub(crate) fn clear_away(&mut self, i: usize) {
        if !self.heaps.iter().any(|h| h.at as usize == i) {
            return;
        }
        let aside = World::around(i).find(|&c| c != i && self.tile(c).walkable());
        let (gone, stay): (Vec<Heap>, Vec<Heap>) = self.heaps.iter().partition(|h| h.at as usize == i);
        self.heaps = stay;
        for h in gone {
            match aside {
                Some(c) => self.leave(c, h.good, h.n as u32),
                None => gain(self.resources.slot(h.good), h.n as u32),
            }
        }
    }

    /// Whether there is anywhere to bring things.
    pub fn has_stores(&self) -> bool { self.how_many(Tile::Store) + self.how_many(Tile::Barrel) > 0 }

    /// Store places and the sides of barrels.
    pub(crate) fn store_cells(&self) -> Vec<u16> {
        let mut cells = Vec::new();
        for (i, t) in self.cells().iter().enumerate() {
            match t {
                Tile::Store => cells.push(i as u16),
                Tile::Barrel => cells.extend(World::around(i).filter(|c| *c != i && self.tile(*c).walkable()).map(|c| c as u16)),
                _ => {}
            }
        }
        cells
    }

    /// Set out for the nearest place to put things.
    fn go_to_stores(&mut self, i: usize) -> bool {
        if !self.has_stores() || self.searches == 0 {
            return false;
        }
        let cells = self.store_cells();
        let ok = self.set_out_at(i, &cells);
        if ok {
            self.dwarves[i].errand = Errand::Bring;
        }
        ok
    }

    /// Set out for the stores with what they carry. If there is no way, they put it down.
    pub(crate) fn bring(&mut self, i: usize) {
        if self.searches == 0 {
            return;
        }
        if self.go_to_stores(i) {
            return;
        }
        let at = self.dwarves[i].at();
        if let Some(l) = self.dwarves[i].load.take() {
            self.leave(at, l.good, l.n as u32);
        }
        self.dwarves[i].errand = Errand::None;
        self.dwarves[i].rest = 60;
    }

    /// There, with a load.
    pub(crate) fn put_away(&mut self, i: usize) {
        let d = &mut self.dwarves[i];
        d.errand = Errand::None;
        if let Some(l) = d.load.take() {
            gain(self.resources.slot(l.good), l.n as u32);
        }
        self.take_tools(i);
    }

    /// Add something to what they carry. What doesn't fit, or is something else, falls down.
    pub(crate) fn take(&mut self, i: usize, good: Good, n: u8) {
        let d = &mut self.dwarves[i];
        let (at, has) = (d.at(), d.load);
        match has {
            Some(l) if l.good != good => self.leave(at, good, n as u32),
            _ => {
                let all = has.map_or(0, |l| l.n) + n;
                d.load = Some(Load { good, n: all.min(CARRY) });
                self.leave(at, good, all.saturating_sub(CARRY) as u32);
            }
        }
    }

    /// Food there is to eat, in the stores or, if they are empty, wherever it lies.
    pub fn food_left(&self) -> u32 { self.resources.food + self.lying(Good::Food) }

    /// One meal. More when it is cold.
    pub(crate) fn eat(&mut self) {
        let mut n = if self.season == Season::Winter { self.winter_meal() } else { MEAL };
        let some = n.min(self.resources.food);
        spend(&mut self.resources.food, some);
        n -= some;
        while n > 0 {
            let Some(k) = self.heaps.iter().position(|h| h.good == Good::Food) else { return };
            let some = n.min(self.heaps[k].n as u32);
            self.heaps[k].n -= some as u16;
            n -= some;
            if self.heaps[k].n == 0 {
                self.heaps.remove(k);
            }
        }
    }

    /// There is room on their back for another tree, if one stands close by.
    pub(crate) fn another_tree(&mut self, i: usize) {
        let room = self.dwarves[i].load.is_some_and(|l| l.n + 3 <= CARRY) && self.searches > 0;
        if room && self.take_on(i, Labor::Wood, true, false) && self.dwarves[i].route.len() > 6 {
            self.dwarves[i].route.clear();
            self.dwarves[i].errand = Errand::None;
        }
    }

    /// In the stores: whoever digs takes a good pick along if there is one.
    pub(crate) fn take_tools(&mut self, i: usize) {
        if self.wants_coat(i) && spend(&mut self.resources.coats, 1) {
            let maker = if self.tailors.is_empty() { u8::MAX } else { self.tailors.remove(0) };
            self.dwarves[i].coat = Some(maker);
            let (me, n) = (self.dwarves[i].name, self.dwarves[i].name());
            if maker != me && self.dwarves.iter().any(|d| d.name == maker) {
                self.add_message(&format!("{n} wears a coat that {} sewed.", crate::world::name_of(maker)));
                self.warm(me, maker, 8, crate::mind::Why::Coat, 0);
            }
        }
        if self.wants_spear(i) && spend(&mut self.resources.spears, 1) {
            let maker = self.take_up(i, Good::Spears);
            self.dwarves[i].spear = Some(maker);
        }
        let d = &self.dwarves[i];
        if d.pick.is_some() || !matches!(d.job, Job::Mining | Job::Helping) || !spend(&mut self.resources.picks, 1) {
            return;
        }
        // The oldest one first. Without a name if it came from somewhere else.
        let maker = self.take_up(i, Good::Picks);
        self.dwarves[i].pick = Some(maker);
        let (me, n) = (self.dwarves[i].name, self.dwarves[i].name());
        if maker != me && self.dwarves.iter().any(|d| d.name == maker) {
            self.add_message(&format!("{n} digs with a pick that {} made.", crate::world::name_of(maker)));
            self.warm(me, maker, 8, crate::mind::Why::Pick, 0);
        }
    }

    /// Pick up what lies here.
    pub(crate) fn pick_up(&mut self, i: usize, p: usize) {
        self.dwarves[i].errand = Errand::None;
        let held = self.dwarves[i].load;
        let Some(k) = self.heaps.iter().position(|h| h.at as usize == p && held.is_none_or(|l| l.good == h.good)) else { return };
        let good = self.heaps[k].good;
        let has = held.map_or(0, |l| l.n);
        let n = (self.heaps[k].n).min((CARRY.saturating_sub(has)) as u16);
        self.heaps[k].n -= n;
        if self.heaps[k].n == 0 {
            self.heaps.remove(k);
        }
        let load = Load { good, n: has + n as u8 };
        self.dwarves[i].load = Some(load);
        // One way for all of it, if there is more close by.
        if load.n < CARRY && self.searches > 0 {
            let near: Vec<u16> = self
                .heaps
                .iter()
                .filter(|h| h.good == good && !self.fetched(h.at) && crate::life::apart(h.at as usize, p).is_some_and(|n| n <= 5))
                .map(|h| h.at)
                .collect();
            if !near.is_empty() && self.set_out_at(i, &near) {
                if self.dwarves[i].route.len() <= 9 {
                    self.dwarves[i].errand = Errand::Fetch(self.end_of_route(i) as u16);
                    return;
                }
                self.dwarves[i].route.clear();
            }
        }
    }

    /// Somebody is on the way to fetch it.
    fn fetched(&self, p: u16) -> bool { self.dwarves.iter().any(|d| d.errand == Errand::Fetch(p)) }

    // ---- what is wanted ----

    /// How much of something there should be. Nothing says so: none. Food is meant for the seven who
    /// came first, and grows with everybody who joins them.
    pub fn target(&self, good: Good) -> u32 {
        let keep = KEEP.iter().position(|k| k.0 == good).map_or(0, |k| self.plan.keep[k] as u32);
        if good == Good::Food { keep * self.dwarves.len().max(7) as u32 / 7 } else { keep }
    }

    fn short_of(&self, good: Good) -> bool { self.all_of(good) < self.target(good) }

    /// Whether this should be made now, and can be.
    fn due(&self, r: usize) -> bool {
        let recipe = &RECIPES[r];
        let asked = self.plan.asked[r] > 0;
        // Somebody else is at it already.
        let coming: u32 = self.dwarves.iter().filter(|d| matches!(d.errand, Errand::Make { what, .. } if what as usize == r)).map(|_| recipe.makes.1 as u32).sum();
        let wanted = asked || self.all_of(recipe.makes.0) + coming < self.target(recipe.makes.0);
        // What people eat is not brewed away without being asked.
        let enough = |(g, n): &(Good, u32)| self.resources.get(*g) >= *n + if *g == Good::Food && !asked { 20 } else { 0 };
        wanted && self.how_many(recipe.at) > 0 && recipe.needs.iter().all(enough)
    }

    /// Ask for one batch more of something.
    pub fn ask_for(&mut self, r: usize) -> Asked {
        let recipe = &RECIPES[r];
        if self.how_many(recipe.at) == 0 {
            return Asked::Where(recipe.at);
        }
        let batches = self.plan.asked[r] as u32 + 1;
        if let Some((g, _)) = recipe.needs.iter().find(|(g, n)| self.resources.get(*g) < n * batches) {
            return Asked::OutOf(*g);
        }
        self.plan.asked[r] = self.plan.asked[r].saturating_add(1).min(50);
        self.look_again();
        Asked::Yes
    }

    /// Something has changed that may give people work.
    pub(crate) fn look_again(&mut self) {
        for d in &mut self.dwarves {
            d.rest = d.rest.min(1);
        }
    }

    // ---- who does it ----

    pub(crate) fn look_for_work(&mut self, i: usize) {
        // 1 is due again, but nothing found the last time; 0 has not looked yet.
        if self.dwarves[i].rest > 1 {
            self.dwarves[i].rest -= 1;
            return;
        }
        if self.dwarves[i].load.is_some() {
            return self.bring(i);
        }
        if self.wants_coat(i) && self.go_to_stores(i) {
            return;
        }
        // The very first order of all comes before everything: whoever gave it is watching.
        let first = self.dug == 0 && self.marked_count() > 0 && !self.dwarves.iter().any(|d| d.job == Job::Mining || matches!(d.errand, Errand::Dig(_)));
        let own = self.dwarves[i].job.labor().or(Some(Labor::Dig).filter(|_| first && self.dwarves[i].job == Job::Helping));
        let again = self.dwarves[i].rest == 1;
        // Their own work first, then what comes first for the fortress.
        for k in self.dwarves[i].tried as usize..=LABORS.len() {
            if self.searches == 0 {
                // No time left this turn. Go on here in the next.
                self.dwarves[i].tried = k as u8;
                return;
            }
            let l = match k.checked_sub(1) {
                None => own,
                Some(k) => Some(LABORS[self.plan.first[k] as usize]).filter(|l| own != Some(*l)),
            };
            if l.is_some_and(|l| self.take_on(i, l, k == 0, again)) {
                self.dwarves[i].tried = 0;
                self.dwarves[i].rest = 0;
                return;
            }
        }
        // Nothing to do or no way there. Look again in a while.
        self.dwarves[i].tried = 0;
        self.dwarves[i].rest = 7;
    }

    /// Whether a guard should fetch a spear now.
    fn wants_spear(&self, i: usize) -> bool {
        let d = &self.dwarves[i];
        d.job == Job::Guarding && d.spear.is_none() && self.resources.spears > 0
    }

    /// Find something of this kind to do and set out for it.
    fn take_on(&mut self, i: usize, l: Labor, own: bool, again: bool) -> bool {
        let taken = |w: &World, e: Errand| w.dwarves.iter().any(|d| d.errand == e);
        match l {
            Labor::Watch => (own && self.wants_spear(i) && self.go_to_stores(i)) || self.look_for_traps(i) || (own && self.look_for_practice(i)),
            Labor::Dig => {
                // First a better pick, if there is one for them.
                let coming = self.dwarves.iter().filter(|d| d.errand == Errand::Bring && d.load.is_none()).count() as u32;
                let better = self.dwarves[i].pick.is_none() && self.resources.picks > coming && self.marked_count() > 0;
                (better && self.go_to_stores(i)) || self.look_for_digging(i, again)
            }
            Labor::Farm => {
                let plots = self.how_many(Tile::Farm) + self.how_many(Tile::Crop) > 0;
                // One for every ten meals that are missing, so that not all of them stand in the field.
                let at_it = self.dwarves.iter().filter(|d| matches!(d.errand, Errand::Farm(_))).count() as u32;
                let missing = self.target(Good::Food).saturating_sub(self.all_of(Good::Food));
                if !plots || self.season == Season::Winter || !(own || missing > at_it * 10) {
                    return false;
                }
                let ok = self.set_out(i, |w, c| matches!(w.tile(c), Tile::Farm | Tile::Crop) && !taken(w, Errand::Farm(c as u16)))
                    // More farmers than plots: share.
                    || (own && self.set_out(i, |w, c| matches!(w.tile(c), Tile::Farm | Tile::Crop)));
                if ok {
                    self.dwarves[i].errand = Errand::Farm(self.end_of_route(i) as u16);
                }
                ok
            }
            Labor::Wood => {
                if self.how_many(Tile::Tree) + self.how_many(Tile::Fungus) == 0 || !(own || self.short_of(Good::Wood)) {
                    return false;
                }
                let tree = |w: &World, c: usize| {
                    b"wens".iter().filter_map(|way| step(c, *way)).find(|&t| w.tile(t).fellable() && w.is_known(t) && !taken(w, Errand::Cut(t as u16)))
                };
                let ok = self.set_out(i, |w, c| tree(w, c).is_some());
                if ok {
                    let t = tree(self, self.end_of_route(i)).unwrap_or(0);
                    self.dwarves[i].errand = Errand::Cut(t as u16);
                }
                ok
            }
            Labor::Carry => {
                let free: Vec<u16> = self.heaps.iter().map(|h| h.at).filter(|h| !self.fetched(*h)).collect();
                let ok = !free.is_empty() && self.has_stores() && self.set_out_at(i, &free);
                if ok {
                    self.dwarves[i].errand = Errand::Fetch(self.end_of_route(i) as u16);
                }
                ok
            }
            Labor::Make => {
                let due: Vec<usize> = (0..RECIPES.len()).filter(|r| self.due(*r)).collect();
                if due.is_empty() {
                    return false;
                }
                let busy = |w: &World, p: usize| w.dwarves.iter().any(|d| matches!(d.errand, Errand::Make { at, .. } if at as usize == p));
                let first = |t: Tile| due.iter().copied().find(|r| RECIPES[*r].at == t);
                let shops: Vec<usize> = (0..CELLS).filter(|&p| first(self.tile(p)).is_some() && self.is_known(p) && !busy(self, p)).collect();
                let cells: Vec<u16> = shops.iter().flat_map(|p| World::around(*p)).map(|c| c as u16).collect();
                let ok = !cells.is_empty() && self.set_out_at(i, &cells);
                if ok {
                    let end = self.end_of_route(i);
                    let p = World::around(end).find(|c| shops.contains(c)).unwrap_or(shops[0]);
                    self.dwarves[i].errand = Errand::Make { at: p as u16, what: first(self.tile(p)).unwrap_or(0) as u8 };
                    self.dwarves[i].effort = 0;
                }
                ok
            }
        }
    }

    /// Set out for the nearest of these cells.
    pub(crate) fn set_out_at(&mut self, i: usize, cells: &[u16]) -> bool {
        self.mark(cells, true);
        let ok = self.set_out(i, World::is_target);
        self.mark(cells, false);
        ok
    }

    pub(crate) fn work_making(&mut self, i: usize, p: usize, what: usize) {
        let Some(recipe) = RECIPES.get(what).filter(|r| self.tile(p) == r.at) else {
            self.dwarves[i].errand = Errand::None;
            return;
        };
        let has = |w: &World| recipe.needs.iter().all(|(g, n)| w.resources.get(*g) >= *n);
        if !has(self) {
            self.dwarves[i].errand = Errand::None;
            return;
        }
        let d = &mut self.dwarves[i];
        d.progress = Progress::Busy;
        d.effort = d.effort.saturating_add(1);
        if d.effort < recipe.work.saturating_sub(d.skill_making / 3).max(1) {
            return;
        }
        d.effort = 0;
        d.made = d.made.saturating_add(1);
        d.load = Some(Load { good: recipe.makes.0, n: recipe.makes.1 });
        d.errand = Errand::None;
        for (g, n) in recipe.needs {
            spend(self.resources.slot(*g), *n);
        }
        self.plan.asked[what] = self.plan.asked[what].saturating_sub(1);
        if self.below(6) == 0 {
            let d = &mut self.dwarves[i];
            d.skill_making = d.skill_making.saturating_add(1).min(SKILL_MAX);
        }
        let n = self.dwarves[i].name();
        match recipe.makes.0 {
            Good::Picks => {
                self.makers.push(self.dwarves[i].name);
                self.add_message(&format!("{n} has made a good pick."));
            }
            Good::Spears => {
                self.smiths.push(self.dwarves[i].name);
                self.add_message(&format!("{n} has forged a spear."));
            }
            Good::Trinkets => {
                self.add_message(&format!("{n} has made a trinket of metal and bright stone."));
                self.remember(i, crate::mind::What::Made, 0, Good::Trinkets as u8);
            }
            Good::Coats => {
                self.tailors.push(self.dwarves[i].name);
                self.add_message(&format!("{n} has sewn a coat."));
            }
            _ => {}
        }
    }

    /// Whether they are at something the plan has asked for, or just wait.
    pub(crate) fn busy_text(&self, i: usize) -> Option<String> {
        let d = &self.dwarves[i];
        if d.activity != Activity::Working {
            return None;
        }
        let there = d.route.is_empty();
        Some(match d.errand {
            Errand::Fetch(p) => match (self.heap_at(p as usize), there) {
                (Some(h), _) => format!("Fetching {}", h.good.name()),
                (None, _) => "Looking for something to carry".into(),
            },
            Errand::Bring => d.load.map_or("Fetching something from the stores".into(), |l| format!("Carrying {} to the stores", l.good.name())),
            Errand::Make { what, at } => {
                let r = &RECIPES[what as usize % RECIPES.len()];
                if there { r.doing.into() } else { format!("Walking to the {}", self.tile(at as usize).name().to_lowercase()) }
            }
            Errand::Fight if there => format!("Fighting {}", self.fray.as_ref().map_or("", |f| f.kin.them())),
            Errand::Fight => "Running to the fight".into(),
            Errand::Set(_) if there => "Setting a trap".into(),
            Errand::Set(_) => "Walking to a sprung trap".into(),
            _ => return None,
        })
    }

    /// What stops the plan from being kept, in words, the most pressing first.
    pub fn trouble_with(&self, k: usize) -> Option<String> {
        let good = KEEP[k].0;
        if self.all_of(good) >= self.target(good) {
            return None;
        }
        let Some(r) = RECIPES.iter().find(|r| r.makes.0 == good) else {
            return match good {
                Good::Food if self.season == Season::Winter => Some("nothing grows in winter".into()),
                Good::Wood if self.how_many(Tile::Tree) + self.how_many(Tile::Fungus) == 0 => Some("no trees are left".into()),
                _ => None,
            };
        };
        if self.how_many(r.at) == 0 {
            return Some(format!("needs a {}", r.at.name().to_lowercase()));
        }
        r.needs.iter().find(|(g, n)| self.resources.get(*g) < *n).map(|(g, _)| format!("out of {}", g.name()))
    }

    /// Fill the plan of an older fortress with stores: what lies outside the world is dropped.
    pub(crate) fn mend_work(&mut self) {
        let map = self.cells().to_vec();
        self.heaps.retain(|h| (h.at as usize) < CELLS && h.n > 0 && map[h.at as usize].walkable());
        self.heaps.truncate(MAX_HEAPS);
        self.makers.truncate(self.all_of(Good::Picks) as usize);
        self.smiths.truncate(self.all_of(Good::Spears) as usize);
        self.plan = std::mem::take(&mut self.plan).mended();
    }

    /// The store places in the room where a new fortress keeps its barrels.
    pub(crate) fn first_stores(&mut self) {
        for i in (0..LEVEL).filter(|i| (22..=28).contains(&(i % crate::MAP_W)) && (13..=15).contains(&(i / crate::MAP_W))) {
            if self.tile(i) == Tile::Floor {
                self.put(i, if i % crate::MAP_W == 22 && i / crate::MAP_W == 13 { Tile::Still } else { Tile::Store });
            }
        }
    }
}
