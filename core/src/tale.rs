//! Small stories that ask something of you. Each one comes once before any comes twice.

use crate::mind::{Fear, Like, What, Why};
use crate::world::{gain, spend, World, STAT_MAX};
use crate::{Dwarf, Job, Season, Tile};
use serde::{Deserialize, Serialize};

/// A story waiting for an answer.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Pending {
    pub id: u8,
    /// The dwarves in it, as indices into [`NAMES`](crate::world::NAMES).
    pub who: u8,
    pub other: u8,
}

pub struct Tale {
    pub title: &'static str,
    /// `{a}` and `{b}` are dwarves.
    pub text: &'static str,
    pub choices: [&'static str; 2],
    /// 16 by 16.
    pub icon: [u16; 16],
}

pub const COUNT: usize = 12;

pub const TALES: [Tale; COUNT] = [
    Tale {
        title: "A light in the rain",
        text: "An old woman with a lantern stands at the gate. She has walked all day and asks for a bed until morning. {a} looks at you.",
        choices: ["Let her in (3 food)", "Send her on her way"],
        icon: [0x0180, 0x0240, 0x0240, 0x07E0, 0x0FF0, 0x0810, 0x0990, 0x0BD0, 0x0BD0, 0x0990, 0x0810, 0x0FF0, 0x07E0, 0x0000, 0x2424, 0x4848],
    },
    Tale {
        title: "Three knocks",
        text: "{a} puts an ear to the rock at the end of the shaft. Knock, knock, knock. It comes from the other side.",
        choices: ["Knock back", "Leave it be"],
        icon: [0xFFFF, 0x8001, 0xBC3D, 0x8421, 0xF7EF, 0x8811, 0x8BD1, 0xFC3F, 0x8421, 0x8421, 0xF66F, 0x9189, 0x9189, 0xEE77, 0x8001, 0xFFFF],
    },
    Tale {
        title: "The peddler",
        text: "A peddler has pushed a cart up the hill. The wheel is broken and the load is good timber. He would take stone for it, to mend the road.",
        choices: ["Trade 10 stone for 15 wood", "Wish him luck"],
        icon: [0x0000, 0x0000, 0x7FF8, 0x4008, 0x7FF8, 0x4008, 0x7FF8, 0x400C, 0x7FFF, 0x0E00, 0x1100, 0x2A80, 0x2480, 0x2A80, 0x1100, 0x0E00],
    },
    Tale {
        title: "A gray cat",
        text: "A gray cat has walked in with the last cart, sat down in the hall and started to wash. {a} has already given it a name.",
        choices: ["It can stay", "Put it out"],
        icon: [0x0000, 0x4040, 0x60C0, 0x7FC0, 0x4040, 0x5140, 0x4440, 0x4040, 0x3F86, 0x2089, 0x4049, 0x4041, 0x4042, 0x504C, 0x5150, 0x7FE0],
    },
    Tale {
        title: "The feast",
        text: "The evenings are long. {a} says a fortress that never feasts is only a hole in the ground, and {b} has already found the big table cloth.",
        choices: ["Feast (12 food, 6 drink)", "Not this year"],
        icon: [0x0000, 0x0000, 0x1FE0, 0x1FFC, 0x1026, 0x1522, 0x1522, 0x1522, 0x1526, 0x153C, 0x1520, 0x1020, 0x1FE0, 0x1FE0, 0x0000, 0xFFFF],
    },
    Tale {
        title: "Water in the hall",
        text: "The pond has found a way in. It drips in the hall, then it runs. {a} says stone would hold it, if it is quick.",
        choices: ["Build it off (8 stone)", "Move the food instead"],
        icon: [0x0100, 0x0100, 0x0280, 0x0280, 0x0440, 0x0820, 0x0820, 0x1010, 0x1210, 0x1410, 0x0820, 0x07C0, 0x0000, 0x638C, 0x9C73, 0x0000],
    },
    Tale {
        title: "One good stone",
        text: "{a} has found a stone without a single crack in it and wants to carve it. It would take a week and somebody else would have to do the work.",
        choices: ["Let it be carved", "There is work to do"],
        icon: [0x0000, 0x0FF0, 0x1008, 0x2664, 0x2994, 0x2814, 0x2424, 0x2244, 0x2184, 0x2004, 0x2004, 0x2FF4, 0x2004, 0x2FF4, 0x2004, 0x7FFE],
    },
    Tale {
        title: "The chair",
        text: "{a} and {b} both say the chair by the fire is theirs. Neither of them will sit anywhere else, and it is getting loud.",
        choices: ["It is {a}'s", "It is {b}'s"],
        icon: [0x1800, 0x1800, 0x1800, 0x1800, 0x1800, 0x1800, 0x1800, 0x1FF8, 0x1FF8, 0x1FF8, 0x1818, 0x1818, 0x1818, 0x1818, 0x1818, 0x1818],
    },
    Tale {
        title: "A star fell",
        text: "In the night a star came down on the hill. It is lying in the grass, still warm, about as big as an anvil.",
        choices: ["Bring it in", "Leave it and make a wish"],
        icon: [0x0007, 0x000E, 0x001C, 0x0438, 0x0470, 0x0EE0, 0x0EC0, 0xFFE0, 0x7FC0, 0x3F80, 0x1F00, 0x3F80, 0x3B80, 0x71C0, 0x60C0, 0x4040],
    },
    Tale {
        title: "The goat",
        text: "A goat has been standing among the crops since this morning. It wears a bell, so it is somebody's. {a} is fond of it already.",
        choices: ["Find out whose it is", "Goat is good in a stew"],
        icon: [0x0000, 0x0012, 0x0024, 0x003C, 0x003E, 0x0037, 0x4FFF, 0x7FFC, 0x7FF8, 0x3FF8, 0x3FF0, 0x3FF0, 0x3030, 0x3030, 0x3030, 0x3838],
    },
    Tale {
        title: "Something green",
        text: "Behind the barrels {a} has found mushrooms that glow. {b} says they are good for you. {a} says the last one who said that saw their grandmother for a week.",
        choices: ["Eat them", "Grow them for light"],
        icon: [0x0000, 0x07E0, 0x1818, 0x2C04, 0x4C32, 0x4032, 0x4302, 0x7FFE, 0x0420, 0x0420, 0x0420, 0x0420, 0x0420, 0x0810, 0x0FF0, 0x0000],
    },
    Tale {
        title: "The map",
        text: "In the lining of an old coat {a} finds a map. It shows this hill, and a cross where no tunnel goes.",
        choices: ["Look for the cross", "Sell the map"],
        icon: [0x0000, 0x7FFE, 0x4002, 0x5C02, 0x4202, 0x410A, 0x4092, 0x4062, 0x4062, 0x4092, 0x490A, 0x5402, 0x4802, 0x4002, 0x7FFE, 0x0000],
    },
];

impl Tale {
    /// `line` with the names filled in.
    pub fn fill(line: &str, a: &str, b: &str) -> String { line.replace("{a}", a).replace("{b}", b) }
}

/// What came of it: the line for the chronicle, and what the first dwarf is known for from now on.
type Outcome = (String, &'static str);

/// Whether it could happen here and now.
pub(crate) fn fits(w: &World, id: u8) -> bool {
    let now = match id {
        // The cat comes once.
        3 => w.cat.is_none(),
        4 => matches!(w.season, Season::Autumn | Season::Winter),
        5 => w.get(3, 3) == Tile::Water,
        7 => w.how_many(Tile::Chair) > 0,
        9 => w.how_many(Tile::Crop) > 0,
        10 => w.how_many(Tile::Barrel) > 0,
        _ => true,
    };
    let (a, b) = cast(w, id);
    now && a != b
}

/// Who it happens to: the one it suits best, by name.
pub(crate) fn cast(w: &World, id: u8) -> (u8, u8) {
    // Depends on the day and not on the dice, so that asking twice gives the same answer.
    let luck = |n: u8| (n as u32 + 1).wrapping_mul(w.tick / 10 + 7).wrapping_mul(0x9E37_79B1) >> 28;
    let best = |f: &dyn Fn(&Dwarf) -> i32, not: Option<u8>| {
        w.dwarves.iter().filter(|d| Some(d.name) != not).max_by_key(|d| f(d) * 16 + luck(d.name) as i32).map_or(0, |d| d.name)
    };
    let animals = |d: &Dwarf| d.mind.likes(Like::Animals) as i32 - (d.mind.fear == Some(Fear::Animals)) as i32;
    match id {
        1 | 6 => {
            let a = best(&|d| (d.dug > 0) as i32 + (d.job == Job::Mining) as i32, None);
            (a, best(&|_| 0, Some(a)))
        }
        3 | 9 => {
            let a = best(&animals, None);
            (a, best(&|_| 0, Some(a)))
        }
        // The two who get on worst.
        7 => {
            let pairs = w.dwarves.iter().enumerate().flat_map(|(k, a)| w.dwarves[..k].iter().map(move |b| (b.name, a.name)));
            pairs.min_by_key(|p| w.warmth(p.0, p.1) as i32 * 16 + luck(p.0 ^ p.1.rotate_left(3)) as i32).unwrap_or((0, 0))
        }
        // Somebody who likes a full table.
        4 => {
            let a = best(&|d| d.mind.likes(Like::Company) as i32, None);
            (a, best(&|d| w.warmth(a, d.name) as i32, Some(a)))
        }
        _ => {
            let a = best(&|_| 0, None);
            (a, best(&|_| 0, Some(a)))
        }
    }
}

/// Whether the stores can pay for choice 0 or 1.
pub(crate) fn affordable(w: &World, id: u8, choice: usize) -> bool {
    let r = &w.resources;
    match (id, choice) {
        (0, 0) => r.food >= 3,
        (2, 0) => r.stone >= 10,
        (4, 0) => r.food >= 12 && r.drinks >= 6,
        (5, 0) => r.stone >= 8,
        _ => true,
    }
}

/// Carry out choice 0 or 1. Costs that can't be paid turn a yes into a no.
pub(crate) fn answer(w: &mut World, p: Pending, choice: usize) -> Outcome {
    let a = crate::world::name_of(p.who).to_string();
    let b = crate::world::name_of(p.other).to_string();
    let luck = w.below(2) == 0;
    let yes = choice == 0;
    let r = &mut w.resources;
    let everyone = |w: &mut World, by: i32| {
        for d in &mut w.dwarves {
            d.happiness = (d.happiness as i32 + by).clamp(0, STAT_MAX as i32) as u8;
        }
    };
    let one = |w: &mut World, who: u8, by: i32| {
        for d in w.dwarves.iter_mut().filter(|d| d.name == who) {
            d.happiness = (d.happiness as i32 + by).clamp(0, STAT_MAX as i32) as u8;
        }
    };
    match (p.id, yes) {
        (0, true) if spend(&mut r.food, 3) => {
            if luck {
                gain(&mut r.metal, 4);
                (format!("{a} let an old woman in from the rain. In the morning she was gone, and there were four bars of metal on the pillow."), "letting in the stranger")
            } else {
                everyone(w, 10);
                (format!("{a} let an old woman in from the rain. She told stories until the fire went out."), "letting in the stranger")
            }
        }
        (0, _) => {
            everyone(w, -5);
            ("An old woman was sent back into the rain. Nobody slept well.".into(), "")
        }
        (1, true) if luck => {
            gain(&mut r.ore, 8);
            (format!("{a} knocked back. The wall came down, and behind it was an old mine with the ore still in the carts."), "knocking back")
        }
        (1, true) => {
            one(w, p.who, 15);
            (format!("{a} knocked back. Nobody has knocked since, but {a} says good night to the wall every evening."), "talking to the wall")
        }
        (1, _) => ("Something knocked in the deep. It was left alone.".into(), ""),
        (2, true) if spend(&mut r.stone, 10) => {
            gain(&mut r.wood, 15);
            ("A peddler left his timber and took ten good stones. The road has been better since.".into(), "")
        }
        (2, _) => ("A peddler went by with a broken wheel.".into(), ""),
        (3, true) => {
            w.adopt_cat(p.who);
            (format!("A gray cat moved in. {a} says it was invited."), "the cat")
        }
        (3, _) => {
            one(w, p.who, -20);
            (format!("A cat was put out. {a} did not come to supper."), "missing a cat")
        }
        (4, true) if r.food >= 12 && r.drinks >= 6 => {
            r.food -= 12;
            r.drinks -= 6;
            everyone(w, 25);
            for i in 0..w.dwarves.len() {
                w.remember(i, What::Feast, 0, 0);
            }
            w.warm(p.who, p.other, 25, Why::Feast, 0);
            (format!("A feast was held. {a} danced on the table, {b} under it."), "dancing on the table")
        }
        (4, _) => ("The big table cloth was put away again.".into(), ""),
        (5, true) if spend(&mut r.stone, 8) => {
            one(w, p.who, 10);
            (format!("Water came into the hall. {a} held it back with eight stones and a good many words."), "stopping the flood")
        }
        (5, _) => {
            r.food = r.food.saturating_sub(10);
            ("Water came into the hall and took ten meals with it.".into(), "")
        }
        (6, true) => {
            let about = w.carving_subject();
            for d in w.dwarves.iter_mut().filter(|d| d.name == p.who) {
                d.happiness = STAT_MAX;
                d.energy = d.energy.min(30);
            }
            everyone(w, 5);
            (format!("{a} finished a carving. It shows {about}, and people stop to look at it."), "the carving in the hall")
        }
        (6, _) => {
            one(w, p.who, -15);
            (format!("{a} put a good stone back where it came from."), "")
        }
        (7, _) => {
            let (win, lose, wn, ln) = if yes { (p.who, p.other, &a, &b) } else { (p.other, p.who, &b, &a) };
            one(w, win, 15);
            one(w, lose, -15);
            w.remember_by_name(lose, What::Chair, win, 0);
            w.warm(win, lose, -45, Why::Chair, 0);
            (format!("The chair by the fire was given to {wn}. {ln} has started to build a better one."), "the quarrel about the chair")
        }
        (8, true) => {
            gain(&mut r.metal, 6);
            for d in &mut w.dwarves {
                d.energy = d.energy.saturating_sub(20);
            }
            ("A star fell on the hill. Everybody carried, and it gave six bars of a metal nobody knew.".into(), "")
        }
        (8, _) => {
            everyone(w, 12);
            (format!("A star fell on the hill and was left there. {a} won't say what the wish was."), "a secret wish")
        }
        (9, true) => {
            gain(&mut r.wood, 8);
            gain(&mut r.food, 4);
            (format!("{a} walked a lost goat home and came back with cheese and a cart of wood."), "bringing home the goat")
        }
        (9, _) => {
            gain(&mut r.food, 15);
            one(w, p.who, -20);
            (format!("There was stew for a week. {a} had none of it."), "not eating the stew")
        }
        (10, true) if luck => {
            for d in &mut w.dwarves {
                d.energy = STAT_MAX;
                d.health = STAT_MAX;
            }
            ("Everybody ate the glowing mushrooms and nobody needed sleep for days.".into(), "")
        }
        (10, true) => {
            one(w, p.who, -20);
            (format!("Everybody ate the glowing mushrooms. {a} saw their grandmother for a week."), "seeing their grandmother")
        }
        (10, _) => {
            everyone(w, 8);
            (format!("{a} planted glowing mushrooms along the shaft. It is never quite dark now."), "the lights in the shaft")
        }
        (_, true) if luck => {
            gain(&mut r.ore, 5);
            gain(&mut r.metal, 2);
            (format!("{a} followed an old map and found a box where the cross was, with ore and two bars in it."), "finding the box")
        }
        (_, true) => {
            one(w, p.who, 5);
            (format!("{a} followed an old map and found a hole, with a note in it: too late."), "the hole with the note")
        }
        _ => {
            gain(&mut r.food, 12);
            ("An old map was sold for twelve meals. The buyer was in a hurry.".into(), "")
        }
    }
}

/// Little habits, one for each dwarf.
pub const QUIRKS: [&str; 16] = [
    "Collects round pebbles.",
    "Is afraid of geese.",
    "Hums, always the same tune.",
    "Has never lost at dice, and says so.",
    "Counts the steps, every time.",
    "Talks to the barrels.",
    "Wears two hats in winter.",
    "Knows the name of every tree on the hill.",
    "Writes letters and never sends them.",
    "Laughs before the joke is over.",
    "Can smell rain a day ahead.",
    "Sharpens everything, spoons too.",
    "Once saw the sea.",
    "Sleeps with one boot on.",
    "Keeps a list of slights.",
    "Whittles very small ducks.",
];

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn texts_are_whole_and_pictures_differ() {
        for (i, t) in TALES.iter().enumerate() {
            let all = [t.title, t.text, t.choices[0], t.choices[1]].concat();
            assert!(!Tale::fill(&all, "Odda", "Brum").contains('{'), "{}", t.title);
            assert!(t.icon.iter().map(|r| r.count_ones()).sum::<u32>() > 40, "{}", t.title);
            assert!(TALES[i + 1..].iter().all(|u| u.icon != t.icon));
        }
    }
}
