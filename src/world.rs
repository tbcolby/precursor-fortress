//! World simulation for Dwarf Fortress ASCII.
//! Grid-based fortress with dwarves, rooms, resources, and simple AI.

extern crate alloc;
use alloc::string::String;
use alloc::vec;
use alloc::vec::Vec;
use alloc::format;

pub const MAP_W: usize = 42;
pub const MAP_H: usize = 28;

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Tile {
    Empty,
    Wall,
    Floor,
    Door,
    Bed,
    Table,
    Chair,
    Anvil,
    Barrel,
    Farm,
    Crop,
    Stairs,
    Water,
    Tree,
    Rock,
    Ore,
}

impl Tile {
    pub fn glyph(self) -> char {
        match self {
            Tile::Empty => ' ',
            Tile::Wall => '#',
            Tile::Floor => '.',
            Tile::Door => '+',
            Tile::Bed => 'B',
            Tile::Table => 'T',
            Tile::Chair => 'h',
            Tile::Anvil => 'A',
            Tile::Barrel => 'o',
            Tile::Farm => '~',
            Tile::Crop => '"',
            Tile::Stairs => '<',
            Tile::Water => '=',
            Tile::Tree => 'Y',
            Tile::Rock => '^',
            Tile::Ore => '*',
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            Tile::Empty => "Empty",
            Tile::Wall => "Wall",
            Tile::Floor => "Floor",
            Tile::Door => "Door",
            Tile::Bed => "Bed",
            Tile::Table => "Table",
            Tile::Chair => "Chair",
            Tile::Anvil => "Anvil",
            Tile::Barrel => "Barrel",
            Tile::Farm => "Farm Plot",
            Tile::Crop => "Crop",
            Tile::Stairs => "Stairs",
            Tile::Water => "Water",
            Tile::Tree => "Tree",
            Tile::Rock => "Rock",
            Tile::Ore => "Ore Vein",
        }
    }

    pub fn walkable(self) -> bool {
        matches!(self, Tile::Floor | Tile::Door | Tile::Stairs | Tile::Farm | Tile::Crop)
    }

    pub fn buildable(self) -> bool {
        matches!(self, Tile::Floor)
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum DwarfJob {
    Idle,
    Mining,
    Farming,
    Building,
    Hauling,
    Eating,
    Sleeping,
}

impl DwarfJob {
    pub fn name(self) -> &'static str {
        match self {
            DwarfJob::Idle => "Idle",
            DwarfJob::Mining => "Mining",
            DwarfJob::Farming => "Farming",
            DwarfJob::Building => "Building",
            DwarfJob::Hauling => "Hauling",
            DwarfJob::Eating => "Eating",
            DwarfJob::Sleeping => "Sleeping",
        }
    }
}

#[derive(Debug, Clone)]
pub struct Dwarf {
    pub name: &'static str,
    pub x: usize,
    pub y: usize,
    pub job: DwarfJob,
    pub happiness: u8,
    pub hunger: u8,
    pub energy: u8,
    pub skill_mining: u8,
    pub skill_farming: u8,
    pub skill_building: u8,
}

#[derive(Debug, Clone, Copy)]
pub struct Resources {
    pub stone: u16,
    pub wood: u16,
    pub food: u16,
    pub ore: u16,
    pub metal: u16,
    pub drinks: u16,
}

impl Resources {
    pub fn new() -> Self {
        Self { stone: 30, wood: 20, food: 50, ore: 0, metal: 0, drinks: 20 }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Season { Spring, Summer, Autumn, Winter }

impl Season {
    pub fn name(self) -> &'static str {
        match self {
            Season::Spring => "Spring",
            Season::Summer => "Summer",
            Season::Autumn => "Autumn",
            Season::Winter => "Winter",
        }
    }

    pub fn next(self) -> Self {
        match self {
            Season::Spring => Season::Summer,
            Season::Summer => Season::Autumn,
            Season::Autumn => Season::Winter,
            Season::Winter => Season::Spring,
        }
    }
}

pub struct World {
    pub map: Vec<Tile>,
    pub dwarves: Vec<Dwarf>,
    pub resources: Resources,
    pub year: u16,
    pub season: Season,
    pub day: u8,
    pub tick: u32,
    pub messages: Vec<String>,
    pub cursor_x: usize,
    pub cursor_y: usize,
    pub z_level: u8,
    rng: u32,
}

impl World {
    pub fn new() -> Self {
        let mut w = Self {
            map: vec![Tile::Empty; MAP_W * MAP_H],
            dwarves: Vec::new(),
            resources: Resources::new(),
            year: 1,
            season: Season::Spring,
            day: 1,
            tick: 0,
            messages: Vec::new(),
            cursor_x: MAP_W / 2,
            cursor_y: MAP_H / 2,
            z_level: 1,
            rng: 42,
        };
        w.generate_map();
        w.spawn_dwarves();
        w.add_message("The fortress of Boatmurdered is founded!");
        w
    }

    fn rand(&mut self) -> u32 {
        self.rng = self.rng.wrapping_mul(1103515245).wrapping_add(12345);
        (self.rng >> 16) & 0x7FFF
    }

    fn set(&mut self, x: usize, y: usize, t: Tile) {
        if x < MAP_W && y < MAP_H {
            self.map[y * MAP_W + x] = t;
        }
    }

    pub fn get(&self, x: usize, y: usize) -> Tile {
        if x < MAP_W && y < MAP_H {
            self.map[y * MAP_W + x]
        } else {
            Tile::Wall
        }
    }

    fn generate_map(&mut self) {
        // Fill with rock
        for t in self.map.iter_mut() { *t = Tile::Rock; }

        // Scatter trees on surface (top rows)
        for x in 0..MAP_W {
            for y in 0..4 {
                let r = self.rand() % 10;
                if r < 3 { self.set(x, y, Tile::Tree); }
                else if r < 5 { self.set(x, y, Tile::Empty); }
            }
        }

        // Water source
        for x in 0..6 {
            self.set(x, 3, Tile::Water);
        }

        // Main hall (carved out)
        for x in 10..32 {
            for y in 6..10 {
                self.set(x, y, Tile::Floor);
            }
        }
        // Hall walls
        for x in 9..33 {
            self.set(x, 5, Tile::Wall);
            self.set(x, 10, Tile::Wall);
        }
        for y in 5..11 {
            self.set(9, y, Tile::Wall);
            self.set(32, y, Tile::Wall);
        }
        // Hall entrance
        self.set(20, 5, Tile::Door);
        self.set(21, 5, Tile::Door);

        // Dining tables
        self.set(14, 7, Tile::Table);
        self.set(14, 8, Tile::Chair);
        self.set(18, 7, Tile::Table);
        self.set(18, 8, Tile::Chair);
        self.set(22, 7, Tile::Table);
        self.set(22, 8, Tile::Chair);

        // Bedrooms (left wing)
        for room in 0..3 {
            let rx = 3;
            let ry = 6 + room * 4;
            for x in rx..rx+5 {
                for y in ry..ry+3 {
                    self.set(x, y, Tile::Floor);
                }
            }
            for x in rx-1..rx+6 {
                self.set(x, ry - 1, Tile::Wall);
                self.set(x, ry + 3, Tile::Wall);
            }
            for y in ry-1..ry+4 {
                self.set(rx - 1, y, Tile::Wall);
                self.set(rx + 5, y, Tile::Wall);
            }
            self.set(rx + 5, ry + 1, Tile::Door);
            self.set(rx + 1, ry + 1, Tile::Bed);
        }

        // Workshop (right side)
        for x in 34..40 {
            for y in 6..10 {
                self.set(x, y, Tile::Floor);
            }
        }
        for x in 33..41 {
            self.set(x, 5, Tile::Wall);
            self.set(x, 10, Tile::Wall);
        }
        for y in 5..11 {
            self.set(33, y, Tile::Wall);
            self.set(40, y, Tile::Wall);
        }
        self.set(33, 7, Tile::Door);
        self.set(36, 7, Tile::Anvil);
        self.set(38, 8, Tile::Barrel);

        // Farm plots (below main hall)
        for x in 12..20 {
            for y in 12..15 {
                self.set(x, y, Tile::Farm);
            }
        }
        // Some crops already growing
        self.set(13, 13, Tile::Crop);
        self.set(15, 13, Tile::Crop);
        self.set(17, 13, Tile::Crop);

        // Storage room
        for x in 22..30 {
            for y in 12..16 {
                self.set(x, y, Tile::Floor);
            }
        }
        for x in 21..31 {
            self.set(x, 11, Tile::Wall);
            self.set(x, 16, Tile::Wall);
        }
        for y in 11..17 {
            self.set(21, y, Tile::Wall);
            self.set(30, y, Tile::Wall);
        }
        self.set(25, 11, Tile::Door);
        self.set(24, 13, Tile::Barrel);
        self.set(26, 13, Tile::Barrel);
        self.set(28, 14, Tile::Barrel);

        // Stairs between levels
        self.set(20, 9, Tile::Stairs);

        // Ore veins scattered in rock
        let positions = [(35, 14), (37, 16), (36, 18), (38, 20), (5, 20), (8, 22)];
        for (ox, oy) in positions {
            self.set(ox, oy, Tile::Ore);
        }

        // Deep corridors
        for y in 17..26 {
            self.set(20, y, Tile::Floor);
        }
        for x in 15..26 {
            self.set(x, 20, Tile::Floor);
        }
        self.set(20, 16, Tile::Wall);
        self.set(20, 17, Tile::Door);
    }

    fn spawn_dwarves(&mut self) {
        let names = [
            "Urist", "Bomrek", "Etur", "Kadol", "Aban", "Doren", "Litast",
        ];
        let positions = [
            (15, 7), (19, 7), (23, 8), (4, 7), (4, 11), (36, 8), (14, 13),
        ];
        let jobs = [
            DwarfJob::Idle, DwarfJob::Idle, DwarfJob::Idle,
            DwarfJob::Sleeping, DwarfJob::Sleeping,
            DwarfJob::Building, DwarfJob::Farming,
        ];
        for i in 0..7 {
            let mining = (self.rand() % 6) as u8 + 1;
            let farming = (self.rand() % 6) as u8 + 1;
            let building = (self.rand() % 6) as u8 + 1;
            self.dwarves.push(Dwarf {
                name: names[i],
                x: positions[i].0,
                y: positions[i].1,
                job: jobs[i],
                happiness: 70 + (self.rand() % 30) as u8,
                hunger: 20 + (self.rand() % 30) as u8,
                energy: 50 + (self.rand() % 50) as u8,
                skill_mining: mining,
                skill_farming: farming,
                skill_building: building,
            });
        }
    }

    pub fn add_message(&mut self, msg: &str) {
        self.messages.push(String::from(msg));
        if self.messages.len() > 50 {
            self.messages.remove(0);
        }
    }

    pub fn step(&mut self) {
        self.tick += 1;

        // Advance calendar every 10 ticks
        if self.tick % 10 == 0 {
            self.day += 1;
            if self.day > 30 {
                self.day = 1;
                let old = self.season;
                self.season = self.season.next();
                if self.season == Season::Spring {
                    self.year += 1;
                    self.add_message(&format!("Year {} begins!", self.year));
                }
                self.add_message(&format!("{} has arrived.", self.season.name()));

                // Seasonal events
                match old {
                    Season::Summer => {
                        // Harvest
                        let mut harvested = 0u16;
                        for i in 0..self.map.len() {
                            if self.map[i] == Tile::Crop {
                                self.map[i] = Tile::Farm;
                                harvested += 5;
                            }
                        }
                        if harvested > 0 {
                            self.resources.food += harvested;
                            self.add_message(&format!("Harvest! +{} food.", harvested));
                        }
                    }
                    Season::Spring => {
                        // Plant crops
                        let mut planted = 0;
                        for i in 0..self.map.len() {
                            if self.map[i] == Tile::Farm && planted < 6 {
                                self.map[i] = Tile::Crop;
                                planted += 1;
                            }
                        }
                        if planted > 0 {
                            self.add_message(&format!("{} crops planted.", planted));
                        }
                    }
                    _ => {}
                }
            }
        }

        // Dwarf AI tick
        for i in 0..self.dwarves.len() {
            // Consume resources
            if self.tick % 5 == 0 {
                let d = &mut self.dwarves[i];
                d.hunger = d.hunger.saturating_add(3);
                d.energy = d.energy.saturating_sub(2);

                if d.hunger > 80 && self.resources.food > 0 {
                    d.hunger = d.hunger.saturating_sub(40);
                    d.job = DwarfJob::Eating;
                    self.resources.food -= 1;
                }
                if d.energy < 20 {
                    d.job = DwarfJob::Sleeping;
                    d.energy = d.energy.saturating_add(30);
                }
            }

            // Job actions every 3 ticks
            if self.tick % 3 == 0 {
                let job = self.dwarves[i].job;
                match job {
                    DwarfJob::Mining => {
                        self.resources.stone += 1;
                        if self.rand() % 10 < 2 {
                            self.resources.ore += 1;
                        }
                    }
                    DwarfJob::Farming => {
                        // Tend crops
                    }
                    DwarfJob::Building => {
                        // Consume resources
                    }
                    DwarfJob::Hauling => {
                        self.resources.drinks = self.resources.drinks.saturating_add(1);
                    }
                    DwarfJob::Sleeping => {
                        let d = &mut self.dwarves[i];
                        d.energy = d.energy.saturating_add(10);
                        if d.energy > 80 {
                            d.job = DwarfJob::Idle;
                        }
                    }
                    DwarfJob::Eating => {
                        let d = &mut self.dwarves[i];
                        d.hunger = d.hunger.saturating_sub(10);
                        if d.hunger < 30 {
                            d.job = DwarfJob::Idle;
                        }
                    }
                    DwarfJob::Idle => {
                        // Random movement
                        let dx = (self.rand() % 3) as isize - 1;
                        let dy = (self.rand() % 3) as isize - 1;
                        let nx = (self.dwarves[i].x as isize + dx).max(0) as usize;
                        let ny = (self.dwarves[i].y as isize + dy).max(0) as usize;
                        if nx < MAP_W && ny < MAP_H && self.get(nx, ny).walkable() {
                            self.dwarves[i].x = nx;
                            self.dwarves[i].y = ny;
                        }
                    }
                }
            }

            // Happiness
            let d = &mut self.dwarves[i];
            if d.hunger > 70 { d.happiness = d.happiness.saturating_sub(1); }
            if d.energy < 30 { d.happiness = d.happiness.saturating_sub(1); }
            if d.hunger < 30 && d.energy > 50 { d.happiness = (d.happiness + 1).min(100); }
        }

        // Food consumption
        if self.tick % 20 == 0 && self.resources.food > 0 {
            self.resources.food -= 1;
        }
        if self.tick % 30 == 0 && self.resources.drinks > 0 {
            self.resources.drinks -= 1;
        }

        // Random events
        if self.tick % 50 == 0 {
            let event = self.rand() % 10;
            match event {
                0 => {
                    self.add_message("A caravan has arrived! +10 food, +5 wood.");
                    self.resources.food += 10;
                    self.resources.wood += 5;
                }
                1 => {
                    self.add_message("A dwarf has thrown a tantrum!");
                    if let Some(d) = self.dwarves.iter_mut().min_by_key(|d| d.happiness) {
                        d.happiness = d.happiness.saturating_sub(20);
                    }
                }
                2 => {
                    self.add_message("Ore discovered! +3 ore.");
                    self.resources.ore += 3;
                }
                3 => {
                    self.add_message("A migrant worker has arrived... but the fortress is full.");
                }
                _ => {}
            }
        }
    }

    pub fn designate_mine(&mut self, x: usize, y: usize) -> bool {
        if self.get(x, y) == Tile::Rock || self.get(x, y) == Tile::Ore {
            let was_ore = self.get(x, y) == Tile::Ore;
            self.set(x, y, Tile::Floor);
            self.resources.stone += 2;
            if was_ore { self.resources.ore += 3; }
            // Assign nearest idle dwarf
            if let Some(d) = self.dwarves.iter_mut().find(|d| d.job == DwarfJob::Idle) {
                d.job = DwarfJob::Mining;
                self.add_message(&format!("{} begins mining.", d.name));
            }
            true
        } else {
            false
        }
    }

    pub fn build_furniture(&mut self, x: usize, y: usize, tile: Tile) -> bool {
        if !self.get(x, y).buildable() { return false; }
        let cost_ok = match tile {
            Tile::Bed | Tile::Table | Tile::Chair => self.resources.wood >= 3,
            Tile::Anvil => self.resources.metal >= 5,
            Tile::Barrel => self.resources.wood >= 2,
            Tile::Door => self.resources.wood >= 2,
            Tile::Wall => self.resources.stone >= 3,
            _ => false,
        };
        if !cost_ok { return false; }
        match tile {
            Tile::Bed | Tile::Table | Tile::Chair => self.resources.wood -= 3,
            Tile::Anvil => self.resources.metal -= 5,
            Tile::Barrel => self.resources.wood -= 2,
            Tile::Door => self.resources.wood -= 2,
            Tile::Wall => self.resources.stone -= 3,
            _ => {}
        }
        self.set(x, y, tile);
        self.add_message(&format!("{} built at ({},{}).", tile.name(), x, y));
        true
    }

    pub fn assign_job(&mut self, dwarf_idx: usize, job: DwarfJob) {
        if dwarf_idx < self.dwarves.len() {
            let name = self.dwarves[dwarf_idx].name;
            self.dwarves[dwarf_idx].job = job;
            self.add_message(&format!("{} assigned to {}.", name, job.name()));
        }
    }

    pub fn smelt_ore(&mut self) -> bool {
        if self.resources.ore >= 3 {
            self.resources.ore -= 3;
            self.resources.metal += 2;
            self.add_message("Ore smelted into metal bars.");
            true
        } else {
            false
        }
    }

    pub fn brew_drinks(&mut self) -> bool {
        if self.resources.food >= 5 {
            self.resources.food -= 5;
            self.resources.drinks += 8;
            self.add_message("Food brewed into drinks.");
            true
        } else {
            false
        }
    }

    pub fn fortress_score(&self) -> u32 {
        let rooms = self.map.iter().filter(|t| **t == Tile::Floor).count() as u32;
        let furniture = self.map.iter().filter(|t| matches!(t,
            Tile::Bed | Tile::Table | Tile::Chair | Tile::Anvil | Tile::Barrel
        )).count() as u32;
        let wealth = self.resources.stone as u32 + self.resources.wood as u32 * 2
            + self.resources.metal as u32 * 5 + self.resources.food as u32;
        let happiness: u32 = self.dwarves.iter().map(|d| d.happiness as u32).sum();
        rooms * 2 + furniture * 10 + wealth + happiness
    }
}
