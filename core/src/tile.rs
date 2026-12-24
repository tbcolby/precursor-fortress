//! Map tiles.

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Tile {
    /// Open ground on the surface.
    Grass,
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
    Water,
    Tree,
    Rock,
    Ore,
    // Below the hill, since 0.3.
    /// Bright stone, worth something only because it is pretty.
    Gem,
    /// Joins this level to the one below or above if there are stairs there too.
    Stairs,
    /// The floor of a cave nobody dug.
    Cave,
    /// A mushroom as tall as a tree.
    Fungus,
    /// Paving, far down.
    Road,
    /// Where somebody lies, since 0.4.
    Grave,
    // Since 0.5.
    /// A place to put things.
    Store,
    Furnace,
    Still,
    Bench,
    /// Since 0.6.
    Hearth,
    // Since 0.7.
    /// A strong door. People of the fortress have the key.
    Gate,
    Trap,
    /// A trap that has closed.
    Sprung,
    /// A wall with a picture in it, since 0.8.
    Carving,
}

impl Tile {
    pub const ALL: [Tile; 30] = [
        Tile::Grass,
        Tile::Wall,
        Tile::Floor,
        Tile::Door,
        Tile::Bed,
        Tile::Table,
        Tile::Chair,
        Tile::Anvil,
        Tile::Barrel,
        Tile::Farm,
        Tile::Crop,
        Tile::Water,
        Tile::Tree,
        Tile::Rock,
        Tile::Ore,
        Tile::Gem,
        Tile::Stairs,
        Tile::Cave,
        Tile::Fungus,
        Tile::Road,
        Tile::Grave,
        Tile::Store,
        Tile::Furnace,
        Tile::Still,
        Tile::Bench,
        Tile::Hearth,
        Tile::Gate,
        Tile::Trap,
        Tile::Sprung,
        Tile::Carving,
    ];

    /// One distinct character per tile; also the save encoding.
    pub fn glyph(self) -> char {
        match self {
            Tile::Grass => ',',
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
            Tile::Water => '=',
            Tile::Tree => 'Y',
            Tile::Rock => '^',
            Tile::Ore => '*',
            Tile::Gem => '%',
            Tile::Stairs => 'X',
            Tile::Cave => ':',
            Tile::Fungus => 'f',
            Tile::Road => '_',
            Tile::Grave => 'n',
            Tile::Store => 's',
            Tile::Furnace => 'F',
            Tile::Still => 'S',
            Tile::Bench => 'b',
            Tile::Hearth => 'H',
            Tile::Gate => 'G',
            Tile::Trap => 'v',
            Tile::Sprung => 'w',
            Tile::Carving => 'c',
        }
    }

    pub fn from_glyph(c: char) -> Option<Tile> { Tile::ALL.into_iter().find(|t| t.glyph() == c) }

    pub fn name(self) -> &'static str {
        match self {
            Tile::Grass => "Grass",
            Tile::Wall => "Wall",
            Tile::Floor => "Floor",
            Tile::Door => "Door",
            Tile::Bed => "Bed",
            Tile::Table => "Table",
            Tile::Chair => "Chair",
            Tile::Anvil => "Anvil",
            Tile::Barrel => "Barrel",
            Tile::Farm => "Farm plot",
            Tile::Crop => "Crop",
            Tile::Water => "Water",
            Tile::Tree => "Tree",
            Tile::Rock => "Rock",
            Tile::Ore => "Ore vein",
            Tile::Gem => "Bright stone",
            Tile::Stairs => "Stairs",
            Tile::Cave => "Cave floor",
            Tile::Fungus => "Giant mushroom",
            Tile::Road => "Old road",
            Tile::Grave => "Grave",
            Tile::Store => "Store",
            Tile::Furnace => "Furnace",
            Tile::Still => "Still",
            Tile::Bench => "Bench",
            Tile::Hearth => "Hearth",
            Tile::Gate => "Strong door",
            Tile::Trap => "Trap",
            Tile::Sprung => "Sprung trap",
            Tile::Carving => "Carving",
        }
    }

    pub fn walkable(self) -> bool {
        matches!(
            self,
            Tile::Grass
                | Tile::Floor
                | Tile::Door
                | Tile::Farm
                | Tile::Crop
                | Tile::Bed
                | Tile::Chair
                | Tile::Stairs
                | Tile::Cave
                | Tile::Road
                | Tile::Grave
                | Tile::Store
                | Tile::Gate
                | Tile::Trap
                | Tile::Sprung
        )
    }

    /// Only bare floor can be built on, dug or not.
    pub fn buildable(self) -> bool { matches!(self, Tile::Floor | Tile::Cave) }

    /// Can be dug out.
    pub fn diggable(self) -> bool { matches!(self, Tile::Rock | Tile::Ore | Tile::Gem) }

    /// Something to cut for wood.
    pub fn fellable(self) -> bool { matches!(self, Tile::Tree | Tile::Fungus) }

    /// Belongs to a cave: seen as a whole by whoever breaks in.
    pub fn open_cave(self) -> bool { matches!(self, Tile::Cave | Tile::Fungus | Tile::Water | Tile::Stairs | Tile::Road) }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn glyphs_are_unique_and_round_trip() {
        for a in Tile::ALL {
            assert_eq!(Tile::from_glyph(a.glyph()), Some(a));
            for b in Tile::ALL {
                assert!(a == b || a.glyph() != b.glyph());
            }
        }
        assert_eq!(Tile::from_glyph('Z'), None);
    }
}
