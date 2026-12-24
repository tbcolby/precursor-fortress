//! What goes on in them: what each one likes and fears, who gets on with whom and since when, what
//! they remember, and what they do about it in their free time.
//!
//! Nothing here is made up afterwards. Every bond has a reason and every memory a day, both
//! written down at the moment the thing happened in the simulation.

use crate::life::{apart, Kind};
use crate::path::step;
use crate::world::{name_of, xyz, Season, LEVEL, NAMES, STAT_MAX, UNHAPPY};
use crate::{Activity, Errand, Job, Tile, World};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Like {
    Company,
    Quiet,
    Woods,
    Water,
    Deep,
    Animals,
    Growing,
    Work,
}

impl Like {
    pub const ALL: [Like; 8] = [Like::Company, Like::Quiet, Like::Woods, Like::Water, Like::Deep, Like::Animals, Like::Growing, Like::Work];

    pub fn text(self) -> &'static str {
        match self {
            Like::Company => "company",
            Like::Quiet => "quiet",
            Like::Woods => "trees",
            Like::Water => "water",
            Like::Deep => "the deep",
            Like::Animals => "animals",
            Like::Growing => "things that grow",
            Like::Work => "a day's work",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Fear {
    Deep,
    Water,
    Animals,
    Alone,
}

impl Fear {
    pub const ALL: [Fear; 4] = [Fear::Deep, Fear::Water, Fear::Animals, Fear::Alone];

    pub fn text(self) -> &'static str {
        match self {
            Fear::Deep => "the deep",
            Fear::Water => "water",
            Fear::Animals => "animals",
            Fear::Alone => "being alone",
        }
    }

    /// How often it has to be faced before it is gone.
    fn enough(self) -> u8 {
        match self {
            Fear::Deep => 12,
            Fear::Water => 5,
            Fear::Animals => 6,
            Fear::Alone => 8,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Mind {
    pub likes: [Like; 2],
    pub fear: Option<Fear>,
    /// How often they have faced it.
    #[serde(default)]
    pub nerve: u8,
    /// Oldest first.
    #[serde(default)]
    pub memories: Vec<Memory>,
    /// Turns until they can be frightened again.
    #[serde(default)]
    pub shy: u8,
    /// Turns since a quarrel that still show in their face.
    #[serde(default)]
    pub cross: u8,
    /// Turns of the day that are their own.
    #[serde(default)]
    pub leisure: u8,
}

impl Mind {
    /// The same person always turns out the same way.
    pub(crate) fn of(title: u16, name: u8) -> Mind {
        let mut h = (title as u32 + 1).wrapping_mul(0x9E37_79B1) ^ (name as u32 + 3).wrapping_mul(0x85EB_CA6B);
        let mut roll = |n: u32| {
            h ^= h << 13;
            h ^= h >> 17;
            h ^= h << 5;
            ((h as u64 * n as u64) >> 32) as usize
        };
        for _ in 0..4 {
            roll(2);
        }
        let a = Like::ALL[roll(8)];
        let clash = |a: Like, b: Like| a == b || matches!((a, b), (Like::Company, Like::Quiet) | (Like::Quiet, Like::Company));
        let mut b = Like::ALL[roll(8)];
        while clash(a, b) {
            b = Like::ALL[roll(8)];
        }
        let fear = [Some(Fear::Deep), Some(Fear::Water), Some(Fear::Animals), Some(Fear::Alone), Some(Fear::Deep), None][roll(6)];
        // Nobody is afraid of what they like.
        let odd = |l: Like| {
            matches!(
                (l, fear),
                (Like::Deep, Some(Fear::Deep)) | (Like::Water, Some(Fear::Water)) | (Like::Animals, Some(Fear::Animals)) | (Like::Quiet, Some(Fear::Alone))
            )
        };
        let fear = if odd(a) || odd(b) { None } else { fear };
        Mind { likes: [a, b], fear, nerve: 0, memories: Vec::new(), shy: 0, cross: 0, leisure: 0 }
    }

    pub fn likes(&self, l: Like) -> bool { self.likes.contains(&l) }
}

impl Default for Mind {
    fn default() -> Self { Mind::of(0, 0) }
}

/// What is remembered. The numbers are in the saves, so new ones go to the end.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum What {
    /// Stood on this level for the first time.
    FirstDown = 0,
    Bitten,
    SawBite,
    Flood,
    Cave,
    Friends,
    Fallout,
    Mended,
    Bedside,
    Cared,
    Lost,
    Overcame,
    Gem,
    BrokeTable,
    NamedAnimal,
    Hungry,
    Feast,
    Frightened,
    Evening,
    NewFear,
    Quarrel,
    Chair,
    Made,
    /// Listened by the fire. `n` is the year it was about.
    Told,
    Froze,
    // Since 0.7. `n` says against whom.
    Fought,
    Killed,
    // Since 0.8.
    /// A song by the fire, about `who`.
    Sang,
    Carved,
    /// Only on carvings: the day `who` came.
    Came,
    /// Since 0.9: stood in what is left of an old fortress.
    Ruin,
}

const WHATS: [What; 31] = [
    What::FirstDown,
    What::Bitten,
    What::SawBite,
    What::Flood,
    What::Cave,
    What::Friends,
    What::Fallout,
    What::Mended,
    What::Bedside,
    What::Cared,
    What::Lost,
    What::Overcame,
    What::Gem,
    What::BrokeTable,
    What::NamedAnimal,
    What::Hungry,
    What::Feast,
    What::Frightened,
    What::Evening,
    What::NewFear,
    What::Quarrel,
    What::Chair,
    What::Made,
    What::Told,
    What::Froze,
    What::Fought,
    What::Killed,
    What::Sang,
    What::Carved,
    What::Came,
    What::Ruin,
];

/// In a save it is six small numbers.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(from = "[u16; 6]", into = "[u16; 6]")]
pub struct Memory {
    pub what: What,
    /// Somebody else in it, by name.
    pub who: u8,
    /// A level, or another small number that belongs to it.
    pub n: u8,
    pub year: u16,
    pub season: Season,
    /// How much it is still on their mind. Goes down by one a day.
    pub fresh: u8,
}

const SEASONS: [Season; 4] = [Season::Spring, Season::Summer, Season::Autumn, Season::Winter];

impl From<[u16; 6]> for Memory {
    fn from(v: [u16; 6]) -> Self {
        Memory {
            what: WHATS[(v[0] as usize).min(WHATS.len() - 1)],
            who: v[1] as u8,
            n: v[2] as u8,
            year: v[3],
            season: SEASONS[v[4] as usize % 4],
            fresh: v[5].min(100) as u8,
        }
    }
}

impl From<Memory> for [u16; 6] {
    fn from(m: Memory) -> Self { [m.what as u16, m.who as u16, m.n as u16, m.year, m.season as u16, m.fresh as u16] }
}

impl What {
    /// Between somebody and another one, so that everybody's own is another picture.
    pub(crate) fn about_two(self) -> bool {
        matches!(self, What::Friends | What::Fallout | What::Mended | What::Bedside | What::Cared | What::Overcame | What::FirstDown | What::NewFear)
    }

    /// How deep it goes, and which way.
    pub(crate) fn weight(self) -> i32 {
        match self {
            What::Lost => -9,
            What::Bitten => -7,
            What::Fallout => -5,
            What::Hungry => -6,
            What::BrokeTable => -3,
            What::Flood | What::SawBite | What::Quarrel | What::NewFear | What::Chair => -4,
            What::Frightened => -2,
            What::Froze => -6,
            What::Killed => -7,
            What::Fought => 5,
            What::Told | What::Sang | What::Carved => 4,
            What::Came => 0,
            What::Evening => 2,
            What::FirstDown => 3,
            What::Bedside => 4,
            What::Cave | What::Gem | What::Feast | What::Made => 5,
            What::Ruin => 7,
            What::Friends | What::Cared | What::NamedAnimal => 6,
            What::Mended | What::Overcame => 8,
        }
    }
}

const MEMORIES: usize = 7;

/// Why two of them are as they are. The numbers are in the saves.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Why {
    Before = 0,
    Meals,
    Work,
    Evenings,
    Danger,
    Water,
    Bedside,
    Chair,
    LastDrink,
    Beds,
    Noise,
    Table,
    Feast,
    Pick,
    Coat,
    // Since 0.7.
    Side,
    Watch,
}

const WHYS: [Why; 17] = [
    Why::Before,
    Why::Meals,
    Why::Work,
    Why::Evenings,
    Why::Danger,
    Why::Water,
    Why::Bedside,
    Why::Chair,
    Why::LastDrink,
    Why::Beds,
    Why::Noise,
    Why::Table,
    Why::Feast,
    Why::Pick,
    Why::Coat,
    Why::Side,
    Why::Watch,
];

impl Why {
    fn text(self, n: u8) -> String {
        match self {
            Why::Before => "since before they came here".into(),
            Why::Meals => "after many meals together".into(),
            Why::Work => "after days of work side by side".into(),
            Why::Evenings => "after long evenings together".into(),
            Why::Danger => format!("since the hookjaw on level {n}"),
            Why::Water => format!("since the water came in on level {n}"),
            Why::Bedside => "since one of them was hurt and the other stayed".into(),
            Why::Chair => "since the matter of the chair".into(),
            Why::LastDrink => "since the last drink was gone".into(),
            Why::Beds => "since there were too few beds and one of them snored".into(),
            Why::Noise => "because one likes to talk and the other likes quiet".into(),
            Why::Table => "since a table was broken".into(),
            Why::Feast => "since the feast".into(),
            Why::Pick => "since one of them made a good pick and the other got it".into(),
            Why::Coat => "since one of them sewed a coat for the other".into(),
            Why::Side => crate::trouble::side_by_side(n),
            Why::Watch => "after many watches at the door together".into(),
        }
    }
}

/// Between two of them, the same from both sides. In a save it is six small numbers.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(from = "[i16; 6]", into = "[i16; 6]")]
pub struct Bond {
    /// By name, the smaller number first.
    pub a: u8,
    pub b: u8,
    /// -100 to 100.
    pub warmth: i8,
    pub why: Why,
    pub n: u8,
    /// They were not on speaking terms once.
    pub mended: bool,
}

impl From<[i16; 6]> for Bond {
    fn from(v: [i16; 6]) -> Self {
        Bond {
            a: v[0] as u8,
            b: v[1] as u8,
            warmth: v[2].clamp(-100, 100) as i8,
            why: WHYS[(v[3].max(0) as usize).min(WHYS.len() - 1)],
            n: v[4] as u8,
            mended: v[5] != 0,
        }
    }
}

impl From<Bond> for [i16; 6] {
    fn from(b: Bond) -> Self { [b.a as i16, b.b as i16, b.warmth as i16, b.why as i16, b.n as i16, b.mended as i16] }
}

/// From here on they are friends, and from there on they don't speak.
pub const FRIENDS: i8 = 50;
pub const GRUDGE: i8 = -40;
/// Nobody has more close friends than this.
const CLOSE: usize = 3;

/// Where somebody goes in their own time.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Want {
    /// To a friend, by name.
    Friend(u8),
    /// To a friend who is hurt.
    Bedside(u8),
    /// To where somebody lies.
    Grave(u8),
    /// To bed, until it hurts less.
    Rest,
    Like(Like),
    /// To where it is warm. Since 0.6.
    Fire,
    /// To a door, with a spear. Since 0.7.
    Train,
    /// To a wall, with a chisel. Since 0.8.
    Carve(u16),
}

/// Where somebody lies.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Grave {
    pub at: u16,
    pub name: u8,
    pub line: String,
    /// What the songs are made of. Since 0.8.
    #[serde(default)]
    pub life: Option<crate::lore::Life>,
}

impl Grave {
    pub fn name(&self) -> &'static str { name_of(self.name) }
}

/// Below this health they lie down and are looked after.
pub const HURT: u8 = 75;
/// From this level on it is deep enough to be afraid of.
pub const DEEP: usize = 3;

pub const PETS: [&str; 16] = [
    "Pudding", "Button", "Lady Moss", "Crumb", "Old Tom", "Thimble", "Biscuit", "Duchess", "Pebble", "Mister Low", "Turnip", "Wick", "Dumpling",
    "Clover", "Sock", "Admiral",
];

/// `Odda`, `Odda and Brum`, `Odda, Brum and Karv`.
fn list(names: &[&str]) -> Option<String> {
    let (last, rest) = names.split_last()?;
    Some(if rest.is_empty() { last.to_string() } else { format!("{} and {last}", rest.join(", ")) })
}

/// Why somebody feels the way they do.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Cause {
    Seats,
    Beds,
    NoBeds,
    NoDrink,
    NoFood,
    Starving,
    Tired,
    Cat,
    Friends,
    Grudges,
    Working,
    Alone,
    Cold,
    Fire,
    /// Something that was a friend's: whose, and which name.
    Carries(u8),
    Remembers(Memory),
}

impl Want {
    pub fn text(self, there: bool) -> String {
        match (self, there) {
            (Want::Friend(n), true) => format!("Talking with {}", name_of(n)),
            (Want::Friend(n), false) => format!("Off to see {}", name_of(n)),
            (Want::Bedside(n), true) => format!("Sitting with {}, who is hurt", name_of(n)),
            (Want::Bedside(n), false) => format!("Hurrying to {}, who is hurt", name_of(n)),
            (Want::Grave(n), true) => format!("At the grave of {}", name_of(n)),
            (Want::Grave(n), false) => format!("Walking to the grave of {}", name_of(n)),
            (Want::Carve(_), true) => "Carving a wall".into(),
            (Want::Carve(_), false) => "Looking for the right wall".into(),
            (Want::Train, true) => "Practicing at the door".into(),
            (Want::Train, false) => "Going on watch".into(),
            (Want::Fire, true) => "Getting warm".into(),
            (Want::Fire, false) => "Freezing, off to somewhere warm".into(),
            (Want::Rest, true) => "Lying down, hurt".into(),
            (Want::Rest, false) => "Going to bed, hurt".into(),
            (Want::Like(l), true) => match l {
                Like::Company => "Sitting down for a while",
                Like::Quiet => "Enjoying the quiet",
                Like::Woods => "Sitting under the trees",
                Like::Water => "Looking at the water",
                Like::Deep => "Listening to the deep",
                Like::Animals => "Watching the animals",
                Like::Growing => "Watching things grow",
                Like::Work => "Looking at the work",
            }
            .into(),
            (Want::Like(l), false) => match l {
                Like::Company => "Looking for a chair",
                Like::Quiet => "Looking for a quiet place",
                Like::Woods => "Off to the trees",
                Like::Water => "Off to the water",
                Like::Deep => "Going as deep as it goes",
                Like::Animals => "Off to see the animals",
                Like::Growing => "Off to see what grows",
                Like::Work => "Off to look at the work",
            }
            .into(),
        }
    }
}

impl World {
    // ---- who gets on with whom ----

    pub fn bond(&self, a: u8, b: u8) -> Option<&Bond> { self.bonds.iter().find(|x| (x.a, x.b) == (a.min(b), a.max(b))) }

    pub fn warmth(&self, a: u8, b: u8) -> i8 { self.bond(a, b).map_or(0, |b| b.warmth) }

    /// Living friends (or the ones they don't speak to), by name.
    pub fn close_to(&self, name: u8, friends: bool) -> impl Iterator<Item = &Bond> {
        let alive = |n: u8| self.dwarves.iter().any(|d| d.name == n);
        self.bonds
            .iter()
            .filter(move |x| (x.a == name || x.b == name) && if friends { x.warmth >= FRIENDS } else { x.warmth <= GRUDGE })
            .filter(move |x| alive(if x.a == name { x.b } else { x.a }))
    }

    /// Something happened between `a` and `b` (by name). Small kindnesses add up; they don't mend a
    /// grudge, only something that counts does.
    pub(crate) fn warm(&mut self, a: u8, b: u8, by: i32, why: Why, n: u8) {
        let alive = |n: u8| self.dwarves.iter().any(|d| d.name == n);
        if a == b || !alive(a) || !alive(b) {
            return;
        }
        let (a, b) = (a.min(b), a.max(b));
        let at = match self.bonds.iter().position(|x| (x.a, x.b) == (a, b)) {
            Some(k) => k,
            None => {
                self.bonds.push(Bond { a, b, warmth: 0, why, n, mended: false });
                self.bonds.len() - 1
            }
        };
        let was = self.bonds[at].warmth;
        if was <= GRUDGE && by > 0 {
            if by < 15 {
                return;
            }
            self.bonds[at] = Bond { a, b, warmth: 30, why, n, mended: true };
            return self.tell_mended(a, b, why, n);
        }
        let mut now = (was as i32 + by).clamp(-100, 100) as i8;
        // Two who have made up don't fall out again over a little noise.
        if self.bonds[at].mended && why == Why::Noise {
            now = now.max(GRUDGE + 10).min(was.max(GRUDGE + 10));
        }
        if was < FRIENDS && now >= FRIENDS && [a, b].iter().any(|x| self.close_to(*x, true).count() >= CLOSE) {
            now = FRIENDS - 1;
        }
        let turned = (was < FRIENDS && now >= FRIENDS) || (was > GRUDGE && now <= GRUDGE);
        let x = &mut self.bonds[at];
        x.warmth = now;
        if turned || (by.abs() >= 15 && was < FRIENDS && was > GRUDGE) {
            (x.why, x.n) = (why, n);
        }
        if turned {
            self.tell_turned(a, b, now > 0);
        }
    }

    fn tell_turned(&mut self, a: u8, b: u8, friends: bool) {
        let Some(bond) = self.bond(a, b).copied() else { return };
        let (na, nb, why) = (name_of(a), name_of(b), bond.why.text(bond.n));
        let what = if friends { What::Friends } else { What::Fallout };
        self.remember_by_name(a, what, b, bond.why as u8);
        self.remember_by_name(b, what, a, bond.why as u8);
        let line = if friends { format!("{na} and {nb} are friends, {why}.") } else { format!("{na} and {nb} are not speaking, {why}.") };
        self.add_message(&line);
        // Friends who drifted apart a little and are friends again: no news.
        let start = line.split(',').next().unwrap_or(&line);
        if !self.chapters().iter().any(|c| c.text.starts_with(start)) {
            self.write_small(line);
        }
    }

    fn tell_mended(&mut self, a: u8, b: u8, why: Why, n: u8) {
        self.remember_by_name(a, What::Mended, b, n);
        self.remember_by_name(b, What::Mended, a, n);
        let (a, b) = (name_of(a), name_of(b));
        self.add_message(&format!("{a} and {b} are speaking again."));
        let how = match why {
            Why::Danger => format!("Then came the hookjaw on level {n}, and they ran from it together."),
            Why::Water => format!("Then the water came in on level {n}, and they stood in it together."),
            Why::Bedside => "Then one of them was hurt, and it was the other who came.".into(),
            Why::Feast => "Then there was the feast.".into(),
            Why::Side => format!("Then they stood side by side against {}.", if n == 0 { "the gleaners" } else { "the slagback" }),
            _ => "It has passed.".into(),
        };
        self.write_down(format!("{a} and {b} had not spoken for a long time. {how}"));
    }

    // ---- what they remember ----

    pub(crate) fn remember_by_name(&mut self, name: u8, what: What, who: u8, n: u8) {
        if let Some(i) = self.dwarves.iter().position(|d| d.name == name) {
            self.remember(i, what, who, n);
        }
    }

    pub(crate) fn remember(&mut self, i: usize, what: What, who: u8, n: u8) {
        let new = Memory { what, who, n, year: self.year, season: self.season, fresh: 40 };
        self.note_for_the_book(self.dwarves[i].name, new);
        let m = &mut self.dwarves[i].mind.memories;
        // The same thing again is the same memory.
        if let Some(k) = m.iter().position(|o| o.what == what && o.who == who && (o.n == n || !matches!(what, What::Evening | What::NamedAnimal | What::Cave))) {
            m.remove(k);
        }
        m.push(new);
        if m.len() > MEMORIES {
            // What matters least goes, and of two that matter the same, the older one.
            let least = (0..m.len() - 1).min_by_key(|&k| (m[k].what.weight().abs(), k)).unwrap_or(0);
            m.remove(least);
        }
    }

    /// A memory in words, without the day.
    pub fn memory_text(&self, m: &Memory) -> String {
        let (who, n) = (name_of(m.who), m.n);
        match m.what {
            What::FirstDown => format!("standing on level {n}, deeper than ever before"),
            What::Bitten => format!("the hookjaw on level {n}"),
            What::SawBite => format!("how the hookjaw got {who}"),
            What::Flood => format!("wet boots on level {n}, when the water came in"),
            What::Cave => format!("breaking into the cave on level {n}"),
            What::Friends => format!("becoming friends with {who}"),
            What::Fallout => format!("falling out with {who}"),
            What::Mended => format!("making up with {who}"),
            What::Bedside => format!("sitting with {who}, who was hurt"),
            What::Cared => format!("lying there hurt, and {who} staying"),
            What::Lost => format!("the day {who} died"),
            What::Overcame => format!("no longer being afraid of {}", Fear::ALL[n as usize % 4].text()),
            What::Gem => format!("the bright stone from level {n}"),
            What::BrokeTable => format!("the table that broke in the quarrel with {who}"),
            What::NamedAnimal => format!("giving {} a name", PETS[n as usize % PETS.len()]),
            What::Hungry => "going hungry".into(),
            What::Feast => "the feast".into(),
            What::Frightened => format!("a fright on level {n}"),
            What::Evening => match Like::ALL[n as usize % 8] {
                Like::Company => "an evening with the others".into(),
                Like::Quiet => "an hour of quiet".into(),
                Like::Woods => "an hour under the trees".into(),
                Like::Water => "an hour by the water".into(),
                Like::Deep => "an hour far down, with nobody talking".into(),
                Like::Animals => "watching the animals".into(),
                Like::Growing => "watching things grow".into(),
                Like::Work => "a good day's work".into(),
            },
            What::NewFear => format!("how the fear began, on level {n}"),
            What::Quarrel => format!("a quarrel with {who}"),
            What::Chair => format!("losing the chair to {who}"),
            What::Told => format!("{who} by the fire, telling of year {n}"),
            What::Froze => "freezing, and no fire near".into(),
            What::Fought => crate::trouble::stood_up(n),
            What::Killed => "the gleaner who died in the fight".into(),
            What::Sang => format!("the song about {who}"),
            What::Carved => "how the chisel felt".into(),
            What::Came => format!("the day {who} came"),
            What::Ruin => format!("the old hall on level {n}"),
            What::Made => "making a trinket of metal and bright stone".into(),
        }
    }

    /// Why these two are as they are, from the side of `name`.
    pub fn bond_text(&self, name: u8, b: &Bond) -> String {
        let other = name_of(if b.a == name { b.b } else { b.a });
        let why = b.why.text(b.n);
        match (b.warmth >= FRIENDS, b.mended) {
            (true, false) => format!("Friends with {other}, {why}."),
            (true, true) => format!("Friends with {other} after all, {why}."),
            _ => format!("Not speaking to {other}, {why}."),
        }
    }

    // ---- how they feel ----

    /// Everything that weighs on somebody's mood, and how much.
    pub(crate) fn weigh(&self, i: usize, mut f: impl FnMut(i32, Cause)) {
        let d = &self.dwarves[i];
        let r = &self.resources;
        let seats = self.how_many(Tile::Table) + self.how_many(Tile::Chair);
        f((seats.min(20) / 2) as i32, Cause::Seats);
        if self.bed_count() >= self.dwarves.len() {
            f(15, Cause::Beds);
        } else {
            f(0, Cause::NoBeds);
        }
        if r.drinks == 0 {
            f(-20, Cause::NoDrink);
        }
        if r.food == 0 {
            f(-20, Cause::NoFood);
        }
        if d.hunger >= STAT_MAX {
            f(-30, Cause::Starving);
        }
        if d.energy == 0 {
            f(-10, Cause::Tired);
        }
        if self.cat.is_some() {
            f(if d.mind.likes(Like::Animals) { 9 } else { 5 }, Cause::Cat);
        }
        let friends = self.close_to(d.name, true).count() as i32;
        if friends > 0 {
            f(2 + 2 * friends, Cause::Friends);
        }
        let grudges = self.close_to(d.name, false).count() as i32;
        if grudges > 0 {
            f(-3 * grudges.min(3), Cause::Grudges);
        }
        if d.mind.likes(Like::Work) {
            f(if d.job == Job::Idle { -4 } else { 5 }, Cause::Working);
        }
        if d.mind.fear == Some(Fear::Alone) && !self.anybody_near(i, 9) {
            f(-10, Cause::Alone);
        }
        if d.chill >= 50 {
            f(-12, Cause::Cold);
        } else if self.fire_burns() {
            f(5, Cause::Fire);
        }
        if let Some((whose, _)) = self.heirloom(i) {
            f(5, Cause::Carries(whose));
        }
        for m in &d.mind.memories {
            // Fades over a season and a bit.
            let w = m.what.weight() * m.fresh as i32 / 20;
            if w != 0 {
                f(w, Cause::Remembers(*m));
            }
        }
    }

    /// Where a dwarf's happiness is heading.
    pub(crate) fn contentment(&self, i: usize) -> u8 {
        let mut v = 58;
        self.weigh(i, |w, _| v += w);
        v.clamp(0, STAT_MAX as i32) as u8
    }

    /// The reason that weighs most, in words: what they would say if you asked.
    pub fn because(&self, i: usize) -> String {
        let content = self.contentment(i);
        let up = content >= UNHAPPY + 20;
        let mut best = (0, None);
        self.weigh(i, |w, c| {
            // What everybody has is not worth saying if there is something of their own.
            let own = !matches!(c, Cause::Beds | Cause::NoBeds | Cause::Seats | Cause::Cat);
            let w = (if up { w } else { -w }) * if own { 8 } else { 1 };
            if w > best.0 {
                best = (w, Some(c));
            }
        });
        let Some(cause) = best.1 else { return "Nothing much to say.".into() };
        match cause {
            Cause::Seats => "There is somewhere to sit.".into(),
            Cause::Beds => "There is a bed for everyone.".into(),
            Cause::NoBeds => "There are not enough beds.".into(),
            Cause::NoDrink => "There is nothing left to drink.".into(),
            Cause::NoFood => "The food is gone.".into(),
            Cause::Starving => "Has not eaten for days.".into(),
            Cause::Tired => "Could fall asleep standing.".into(),
            Cause::Cat => "There is a cat.".into(),
            Cause::Friends => "It is good to have friends here.".into(),
            Cause::Grudges => "There is somebody here who is better avoided.".into(),
            Cause::Working if up => "There is work to do.".into(),
            Cause::Working => "Would like to have something to do.".into(),
            Cause::Cold => "Is cold to the bone.".into(),
            Cause::Fire => "There is a fire to come home to.".into(),
            Cause::Alone => "Has been alone for too long.".into(),
            Cause::Carries(who) => format!("Has something that was {}'s, and takes care of it.", name_of(who)),
            Cause::Remembers(m) => format!("Keeps thinking of {}.", self.memory_text(&m)),
        }
    }

    fn anybody_near(&self, i: usize, within: usize) -> bool {
        let at = self.dwarves[i].at();
        self.dwarves.iter().enumerate().any(|(k, d)| k != i && apart(at, d.at()).is_some_and(|n| n <= within))
    }

    // ---- fear ----

    /// They have faced it once more. In the end it is gone.
    fn face(&mut self, i: usize) {
        let d = &mut self.dwarves[i];
        let Some(fear) = d.mind.fear else { return };
        d.mind.nerve = d.mind.nerve.saturating_add(1);
        if d.mind.nerve < fear.enough() {
            return;
        }
        d.mind.fear = None;
        d.mind.nerve = 0;
        d.happiness = d.happiness.saturating_add(15).min(STAT_MAX);
        let (n, z) = (d.name(), d.z);
        // Not born with it: something happened, and they still know what.
        let since = self.dwarves[i].mind.memories.iter().find(|m| m.what == What::NewFear).map(|m| m.n);
        self.remember(i, What::Overcame, 0, fear as u8);
        self.add_message(&format!("{n} is no longer afraid of {}.", fear.text()));
        if let Some(from) = since {
            let place = if from == 0 { "on the hill".to_string() } else { format!("on level {from}") };
            return self.write_once(format!("{n} had learned to be afraid of {} {place}. It took a while, and then that was over.", fear.text()));
        }
        self.write_once(match fear {
            Fear::Deep => format!("{n} was afraid of the deep and went down all the same, again and again. One day, on level {z}, the fear was gone."),
            Fear::Water => format!("{n} was afraid of water and got wet so often that it stopped mattering."),
            Fear::Animals => format!("{n} used to run from everything on more than two legs. Now they look at each other and go on with their day."),
            Fear::Alone => format!("{n} could never bear to be alone. After many hours with nobody near, it turned out to be bearable."),
        });
    }

    /// The chronicle tells it the first time.
    fn write_once(&mut self, line: String) {
        let start = |s: &str| s.split('.').next().unwrap_or(s).to_string();
        if !self.chapters().iter().any(|c| start(&c.text) == start(&line)) {
            self.write_down(line);
        }
    }

    /// Something bad enough to leave a mark on somebody who feared nothing.
    pub(crate) fn scar(&mut self, i: usize, fear: Fear) {
        let d = &mut self.dwarves[i];
        let likes = matches!((fear, d.mind.likes(Like::Animals), d.mind.likes(Like::Water)), (Fear::Animals, true, _) | (Fear::Water, _, true));
        // What they got over once doesn't come back so easily.
        let over = d.mind.memories.iter().any(|m| m.what == What::Overcame && m.n == fear as u8);
        if d.mind.fear.is_some() || likes || over || self.below(3) > 0 {
            return;
        }
        let d = &mut self.dwarves[i];
        d.mind.fear = Some(fear);
        d.mind.nerve = 0;
        let (n, z) = (d.name(), d.z);
        self.remember(i, What::NewFear, 0, z);
        self.add_message(&format!("Since then {n} is afraid of {}.", fear.text()));
    }

    /// Look around for what they fear. True if they run.
    pub(crate) fn takes_fright(&mut self, i: usize) -> bool {
        let d = &mut self.dwarves[i];
        d.mind.shy = d.mind.shy.saturating_sub(1);
        d.mind.cross = d.mind.cross.saturating_sub(1);
        if d.mind.shy > 0 {
            return false;
        }
        let at = d.at();
        let near = match d.mind.fear {
            Some(Fear::Animals) => self.creatures.iter().any(|c| apart(c.at as usize, at).is_some_and(|n| n <= 2)),
            Some(Fear::Water) => self.is_wet(at),
            _ => false,
        };
        if !near {
            return false;
        }
        let d = &mut self.dwarves[i];
        d.mind.shy = 100;
        d.happiness = d.happiness.saturating_sub(5);
        d.errand = Errand::Flee(9);
        d.route.clear();
        let z = d.z;
        self.remember(i, What::Frightened, 0, z);
        self.face(i);
        true
    }

    /// Working where it frightens them: it costs something, and it helps.
    pub(crate) fn works_in_fear(&mut self, i: usize) {
        let d = &self.dwarves[i];
        let alone = d.mind.fear == Some(Fear::Alone) && d.mind.shy == 0 && !self.anybody_near(i, 9);
        let deep = d.mind.fear == Some(Fear::Deep) && d.z as usize >= DEEP;
        if deep || alone {
            let d = &mut self.dwarves[i];
            d.happiness = d.happiness.saturating_sub(2);
            if alone {
                d.mind.shy = 40;
            }
            self.face(i);
        }
    }

    // ---- free time ----

    /// Everybody's own hours: meals together, quarrels, visits. Once a turn.
    pub(crate) fn live_together(&mut self) {
        if self.tick % 10 != 0 {
            return;
        }
        for a in 0..self.dwarves.len() {
            for b in 0..a {
                let (x, y) = (&self.dwarves[a], &self.dwarves[b]);
                let Some(far) = apart(x.at(), y.at()).filter(|n| *n <= 4) else { continue };
                self.meet(a, b, far);
            }
        }
    }

    fn meet(&mut self, a: usize, b: usize, far: usize) {
        let (x, y) = (&self.dwarves[a], &self.dwarves[b]);
        let (na, nb) = (x.name, y.name);
        let warmth = self.warmth(na, nb);
        let own = |d: &crate::Dwarf| matches!(d.errand, Errand::Free { .. }) && d.route.is_empty();
        let busy = |d: &crate::Dwarf| d.activity == Activity::Working && d.progress == crate::Progress::Busy && !own(d);
        let eats = |d: &crate::Dwarf| matches!(d.activity, Activity::Eating(_));
        let sleeps = |d: &crate::Dwarf| d.activity == Activity::Sleeping;
        if warmth <= GRUDGE {
            // Too close for two who don't speak.
            let calm = x.mind.cross == 0 && y.mind.cross == 0 && !sleeps(x) && !sleeps(y);
            if far <= 1 && calm {
                self.quarrel(a, b);
            }
            return;
        }
        let shared = x.mind.likes.iter().filter(|l| y.mind.likes(**l)).count() as i32;
        let clash = (x.mind.likes(Like::Company) && y.mind.likes(Like::Quiet)) || (x.mind.likes(Like::Quiet) && y.mind.likes(Like::Company));
        if eats(x) && eats(y) {
            self.warm(na, nb, 9 + 2 * shared, Why::Meals, 0);
        } else if sleeps(x) && sleeps(y) && far <= 1 && self.bed_count() < self.dwarves.len() {
            self.warm(na, nb, -5, Why::Beds, 0);
        } else if own(x) && own(y) {
            if clash {
                self.warm(na, nb, -4, Why::Noise, 0);
            } else {
                self.warm(na, nb, 4 + 2 * shared, Why::Evenings, 0);
            }
        } else if busy(x) && busy(y) && far <= 2 {
            self.warm(na, nb, 2 + shared, Why::Work, 0);
        }
    }

    fn quarrel(&mut self, a: usize, b: usize) {
        let (na, nb) = (self.dwarves[a].name, self.dwarves[b].name);
        for (i, other) in [(a, nb), (b, na)] {
            let d = &mut self.dwarves[i];
            d.happiness = d.happiness.saturating_sub(8);
            d.mind.cross = 60;
            if matches!(d.errand, Errand::Free { .. }) {
                d.errand = Errand::None;
                d.route.clear();
            }
            self.remember(i, What::Quarrel, other, 0);
        }
        let (ta, tb) = (name_of(na), name_of(nb));
        // It gets out of hand when somebody is miserable already and there is something to throw.
        let sad = self.dwarves[a].happiness.min(self.dwarves[b].happiness) < UNHAPPY + 10;
        let at = self.dwarves[a].at();
        let table = b"wens".iter().filter_map(|w| step(at, *w)).chain([at]).find(|&i| matches!(self.tile(i), Tile::Table | Tile::Chair));
        if let Some(t) = table.filter(|_| sad) {
            let thing = self.tile(t).name().to_lowercase();
            self.put(t, Tile::Floor);
            self.remember(a, What::BrokeTable, nb, 0);
            self.remember(b, What::BrokeTable, na, 0);
            self.add_message(&format!("{ta} and {tb} quarreled, and a {thing} is broken."));
            self.write_small(format!("{ta} and {tb} came too close to each other. A {thing} did not survive it."));
        } else {
            self.add_message(&format!("{ta} and {tb} have had words again."));
        }
    }

    /// Choose where to go in their own time. False if nothing came to mind.
    pub(crate) fn look_for_pastime(&mut self, i: usize) -> bool {
        let d = &self.dwarves[i];
        let (me, at) = (d.name, d.at());
        if self.searches == 0 {
            return false;
        }
        if d.health < HURT && d.hunger < 90 {
            let bed = self.set_out(i, |w, c| w.tile(c) == Tile::Bed && w.who(c).is_none_or(|k| k == i));
            if !bed {
                self.dwarves[i].route.clear();
            }
            return self.go_and(i, Want::Rest, 60);
        }
        if let Some(k) = self.friend_in_need(i) {
            let (to, name) = (self.dwarves[k].at(), self.dwarves[k].name);
            let by: Vec<usize> = World::around(to).filter(|c| *c != to && self.who(*c).is_none_or(|k| k == i)).collect();
            if self.set_out(i, |_, c| by.contains(&c)) {
                return self.go_and(i, Want::Bedside(name), 60);
            }
        }
        let mourns = self.dwarves[i].mind.memories.iter().find(|m| m.what == What::Lost && m.fresh > 5).map(|m| m.who);
        if let Some(who) = mourns.filter(|_| self.below(3) == 0) {
            if let Some(g) = self.graves.iter().find(|g| g.name == who).map(|g| g.at as usize) {
                let by: Vec<usize> = World::around(g).collect();
                if self.set_out(i, |_, c| by.contains(&c)) {
                    return self.go_and(i, Want::Grave(who), 14);
                }
            }
        }
        if self.look_for_a_wall(i) {
            return true;
        }
        // On a winter day most of them end up by the fire.
        if self.fire_burns() && self.below(2) == 0 && self.look_for_warmth(i) {
            self.dwarves[i].errand = Errand::Free { want: Want::Fire, left: 30 };
            return true;
        }
        // Friends, and those who may become some.
        let alive = |n: u8| self.dwarves.iter().any(|d| d.name == n);
        let warm = |b: &&Bond| (b.a == me || b.b == me) && b.warmth >= 15;
        let friends: Vec<u8> = self.bonds.iter().filter(warm).map(|b| if b.a == me { b.b } else { b.a }).filter(|n| alive(*n)).collect();
        let roll = self.below(3) as usize;
        let lonely = self.dwarves[i].mind.fear == Some(Fear::Alone);
        if (roll == 2 || lonely) && !friends.is_empty() {
            let who = friends[self.below(friends.len() as u32) as usize];
            if let Some(k) = self.dwarves.iter().position(|d| d.name == who) {
                let to = self.dwarves[k].at();
                let by: Vec<usize> = World::around(to).filter(|c| *c != to).collect();
                if self.set_out(i, |_, c| by.contains(&c)) {
                    return self.go_and(i, Want::Friend(who), 16);
                }
            }
        }
        let like = self.dwarves[i].mind.likes[roll % 2];
        let ok = match like {
            Like::Company => self.set_out(i, |w, c| w.tile(c) == Tile::Chair && w.who(c).is_none_or(|k| k == i)),
            Like::Quiet => {
                let others: Vec<(usize, usize, usize)> = self.dwarves.iter().filter(|d| d.name != me).map(|d| xyz(d.at())).collect();
                self.set_out(i, |_, c| {
                    let (x, y, z) = xyz(c);
                    c != at && others.iter().all(|o| o.2 != z || o.0.abs_diff(x) + o.1.abs_diff(y) > 5)
                })
            }
            Like::Woods => self.set_out_to(i, |t| t == Tile::Tree),
            Like::Water => self.set_out_to(i, |t| t == Tile::Water),
            Like::Growing => self.set_out_to(i, |t| matches!(t, Tile::Crop | Tile::Fungus)),
            Like::Deep => {
                let bottom = self.deepest() * LEVEL;
                bottom > 0 && self.set_out(i, |_, c| c >= bottom)
            }
            Like::Animals => {
                let cat = self.cat.map(|(x, y)| crate::cell(x as usize, y as usize, 0));
                let gentle = self.creatures.iter().filter(|k| k.kind != Kind::Hookjaw && self.is_known(k.at as usize)).map(|k| k.at as usize);
                let by: Vec<usize> = gentle.chain(cat).flat_map(World::around).collect();
                self.set_out(i, |_, c| by.contains(&c))
            }
            Like::Work => false,
        };
        // Not where somebody is they don't speak to.
        let end = self.end_of_route(i);
        if ok && self.dwarves.iter().any(|d| self.warmth(me, d.name) <= GRUDGE && apart(d.at(), end).is_some_and(|n| n <= 2)) {
            self.dwarves[i].route.clear();
            return false;
        }
        ok && self.go_and(i, Want::Like(like), 14)
    }

    /// Set out for the nearest place beside something that people know of.
    fn set_out_to(&mut self, i: usize, what: impl Fn(Tile) -> bool) -> bool {
        let all: Vec<u16> = (0..(self.deepest() + 1) * LEVEL).filter(|&c| what(self.tile(c)) && self.is_known(c)).map(|c| c as u16).collect();
        !all.is_empty() && self.set_out_for(i, &all)
    }

    fn go_and(&mut self, i: usize, want: Want, left: u8) -> bool {
        self.dwarves[i].errand = Errand::Free { want, left };
        true
    }

    /// A friend who lies there hurt, and nobody with them yet.
    pub(crate) fn friend_in_need(&self, i: usize) -> Option<usize> {
        let me = &self.dwarves[i];
        self.dwarves.iter().position(|d| {
            let alone = !self.dwarves.iter().any(|o| o.name != me.name && matches!(o.errand, Errand::Free { want: Want::Bedside(n), .. } if n == d.name));
            // Even somebody they don't speak to, if nobody else is a friend: that is how such things end.
            let close = self.warmth(me.name, d.name) >= FRIENDS
                || (self.warmth(me.name, d.name) <= GRUDGE && self.close_to(d.name, true).next().is_none());
            d.name != me.name && d.lies_hurt() && alone && close
        })
    }

    /// One turn of a pastime, there already.
    pub(crate) fn pass_time(&mut self, i: usize, want: Want, left: u8) {
        self.dwarves[i].errand = if left > 1 { Errand::Free { want, left: left - 1 } } else { Errand::None };
        let (me, at) = (self.dwarves[i].name, self.dwarves[i].at());
        match want {
            Want::Rest => {
                let d = &mut self.dwarves[i];
                if d.hunger >= 95 {
                    d.errand = Errand::None;
                    return;
                }
                if self.tick % 4 == 0 {
                    d.health = (d.health + 1).min(STAT_MAX);
                }
                d.energy = d.energy.saturating_add((self.tick % 3 == 0) as u8).min(STAT_MAX);
                if d.health >= HURT + 10 {
                    d.errand = Errand::None;
                } else if left <= 1 {
                    d.errand = Errand::Free { want, left: 60 };
                }
            }
            Want::Bedside(who) | Want::Friend(who) => {
                let Some(k) = self.dwarves.iter().position(|d| d.name == who) else {
                    self.dwarves[i].errand = Errand::None;
                    return;
                };
                if apart(at, self.dwarves[k].at()).is_none_or(|n| n > 3) {
                    // They have gone somewhere else.
                    self.dwarves[i].errand = Errand::None;
                    return;
                }
                if !matches!(want, Want::Bedside(_)) {
                    if left == 1 {
                        self.dwarves[i].happiness = self.dwarves[i].happiness.saturating_add(6).min(STAT_MAX);
                    }
                    return;
                }
                if !self.dwarves[k].lies_hurt() {
                    // Up again, or gone.
                    self.dwarves[i].errand = Errand::None;
                    return;
                }
                // Company heals.
                if self.tick % 4 == 0 {
                    self.dwarves[k].health = (self.dwarves[k].health + 1).min(STAT_MAX);
                }
                // One illness is one memory, however often they come back.
                let known = self.dwarves[i].mind.memories.iter().any(|m| m.what == What::Bedside && m.who == who && m.fresh > 34);
                if !known {
                    self.remember(i, What::Bedside, who, 0);
                    self.remember(k, What::Cared, me, 0);
                    let (a, b) = (name_of(me), name_of(who));
                    self.add_message(&format!("{a} has left everything to sit with {b}."));
                    self.warm(me, who, 25, Why::Bedside, 0);
                }
            }
            Want::Grave(_) => {
                if left == 1 {
                    for m in self.dwarves[i].mind.memories.iter_mut().filter(|m| m.what == What::Lost) {
                        m.fresh = m.fresh.saturating_sub(4);
                    }
                }
            }
            Want::Train => self.practice(i, left),
            Want::Carve(c) => {
                if left == 1 {
                    self.carve(i, c as usize);
                }
            }
            Want::Fire => {
                // Whoever came for the company stays a little longer.
                if self.dwarves[i].chill < 15 && left > 30 {
                    self.dwarves[i].errand = Errand::None;
                }
            }
            Want::Like(like) => {
                let by = |f: fn(Tile) -> bool| World::around(at).any(|c| f(self.tile(c)));
                let there = match like {
                    Like::Company => self.tile(at) == Tile::Chair,
                    Like::Woods => by(|t| t == Tile::Tree),
                    Like::Water => by(|t| t == Tile::Water),
                    Like::Growing => by(|t| matches!(t, Tile::Crop | Tile::Fungus)),
                    _ => true,
                };
                if !there {
                    // The tree was felled, the chair is gone.
                    self.dwarves[i].errand = Errand::None;
                    return;
                }
                if left != 1 {
                    return;
                }
                let d = &mut self.dwarves[i];
                d.happiness = d.happiness.saturating_add(6).min(STAT_MAX);
                self.remember(i, What::Evening, 0, like as u8);
                if like == Like::Animals {
                    self.name_animal(i);
                }
            }
        }
    }

    /// Whoever spends time with an animal ends up giving it a name.
    fn name_animal(&mut self, i: usize) {
        let at = self.dwarves[i].at();
        let near = |c: &crate::life::Creature| c.pet == 0 && c.kind != Kind::Hookjaw && apart(c.at as usize, at).is_some_and(|n| n <= 3);
        let Some(k) = self.creatures.iter().position(near) else { return };
        let taken = |p: u8| self.creatures.iter().any(|c| c.pet == p);
        let Some(p) = (0..PETS.len() as u8).map(|n| (n + self.tick as u8) % PETS.len() as u8 + 1).find(|p| !taken(*p)) else { return };
        self.creatures[k].pet = p;
        let (kind, z, n) = (self.creatures[k].kind.name(), self.dwarves[i].z, self.dwarves[i].name());
        let pet = PETS[p as usize - 1];
        self.remember(i, What::NamedAnimal, 0, p - 1);
        self.add_message(&format!("{n} calls one of the {kind}s {pet}."));
        self.write_small(format!("{n} spent so long with a {kind} on level {z} that it has a name now: {pet}."));
    }

    // ---- the end of somebody ----

    /// The first seven knew each other: two pairs of friends and two who are not. The same in
    /// every fortress of this name.
    pub(crate) fn old_acquaintances(&mut self) {
        let mut names: Vec<u8> = self.dwarves.iter().map(|d| d.name).filter(|n| self.order != 0 || *n < 7).collect();
        names.sort_by_key(|n| (*n as u32 + 1).wrapping_mul(self.title as u32 * 2 + 1).wrapping_mul(0x9E37_79B1) >> 16);
        for (k, warmth) in [(0, 60), (2, 55), (4, -45)] {
            if let Some([a, b]) = names.get(k..k + 2) {
                self.bonds.push(Bond { a: *a.min(b), b: *a.max(b), warmth, why: Why::Before, n: 0, mended: false });
            }
        }
    }

    /// A new face among them keeps away from names that are taken.
    pub(crate) fn next_name(&mut self) -> u8 {
        let n = NAMES.len() as u8;
        let old = |c: u8| self.ruin().is_some_and(|r| r.tells_of(c));
        let mut at = self.arrivals % n;
        let mut pick = self.name_at(at);
        for k in 0..n {
            let c = self.name_at((self.arrivals % n + k) % n);
            if !self.dwarves.iter().any(|d| d.name() == name_of(c)) && !self.graves.iter().any(|g| name_of(g.name) == name_of(c)) && !old(c) {
                pick = c;
                at = (self.arrivals % n + k) % n;
                break;
            }
        }
        self.arrivals = (at + 1) % n;
        pick
    }

    /// Called with the dwarf already gone from the list.
    pub(crate) fn mourn(&mut self, dead: &crate::Dwarf, stayed: Option<u8>) {
        let life = self.life_of(dead, stayed);
        for i in 0..self.dwarves.len() {
            let w = self.warmth(self.dwarves[i].name, dead.name);
            if w >= 20 {
                self.remember(i, What::Lost, dead.name, dead.z);
                let d = &mut self.dwarves[i];
                d.happiness = d.happiness.saturating_sub(if w >= FRIENDS { 30 } else { 12 });
            }
        }
        // Where they lie: the nearest bare floor.
        let free = |w: &World, c: usize| w.tile(c).buildable() && !w.is_order(c);
        let mut finder = std::mem::take(&mut self.finder);
        let end = finder.route(self.cells(), dead.at(), |c| free(self, c)).map(|r| r.bytes().rev().fold(dead.at(), |at, way| step(at, way).unwrap_or(at)));
        self.finder = finder;
        let end = end.filter(|_| self.graves.len() < 40);
        let buried = end.is_some();
        if let Some(at) = end {
            self.put(at, Tile::Grave);
            self.graves.push(Grave { at: at as u16, name: dead.name, line: dead.story(), life: Some(life) });
        }
        let friends: Vec<&str> = self.dwarves.iter().filter(|_| buried).filter(|d| self.warmth(d.name, dead.name) >= FRIENDS).map(|d| d.name()).collect();
        if let Some(line) = list(&friends) {
            self.write_down(format!("{line} buried {}.", dead.name()));
        }
        self.bonds.retain(|b| b.a != dead.name && b.b != dead.name);
    }

    /// Each morning things are a little further away.
    pub(crate) fn another_day(&mut self) {
        for d in &mut self.dwarves {
            for m in &mut d.mind.memories {
                m.fresh = m.fresh.saturating_sub(1);
            }
        }
    }

    /// A small thing between people: always in the news, in the chronicle only now and then, so
    /// that it doesn't push out what matters.
    pub(crate) fn write_small(&mut self, line: String) {
        if self.small_talk == 0 {
            self.small_talk = 12;
            self.write_down(line);
        }
    }

    /// Whoever is there when somebody is bitten.
    pub(crate) fn witness_bite(&mut self, i: usize, z: u8) {
        let (at, me) = (self.dwarves[i].at(), self.dwarves[i].name);
        self.remember(i, What::Bitten, 0, z);
        self.scar(i, Fear::Animals);
        for k in 0..self.dwarves.len() {
            if k != i && apart(self.dwarves[k].at(), at).is_some_and(|n| n <= 6) {
                let other = self.dwarves[k].name;
                self.remember(k, What::SawBite, me, z);
                self.warm(me, other, 18, Why::Danger, z);
            }
        }
    }

    /// Whoever stands in it when the water comes.
    pub(crate) fn witness_flood(&mut self, at: usize) {
        let z = (at / LEVEL) as u8;
        let there: Vec<u8> = self.dwarves.iter().filter(|d| apart(d.at(), at).is_some_and(|n| n <= 5)).map(|d| d.name).collect();
        for (k, &a) in there.iter().enumerate() {
            self.remember_by_name(a, What::Flood, 0, z);
            for &b in &there[..k] {
                self.warm(a, b, 15, Why::Water, z);
            }
        }
    }

    /// Somebody takes the last drink, and somebody else goes without.
    pub(crate) fn last_drink(&mut self) {
        let thirst = |d: &crate::Dwarf| (d.happiness, d.name);
        let Some(a) = self.dwarves.iter().max_by_key(|d| thirst(d)).map(|d| d.name) else { return };
        let Some(b) = self.dwarves.iter().filter(|d| d.name != a).min_by_key(|d| thirst(d)).map(|d| d.name) else { return };
        self.add_message(&format!("{} had the last drink. {} got none.", name_of(a), name_of(b)));
        self.warm(a, b, -28, Why::LastDrink, 0);
    }
}
