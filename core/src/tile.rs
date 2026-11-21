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
}

impl Tile {
    pub const ALL: [Tile; 15] = [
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
        }
    }

    pub fn walkable(self) -> bool {
        matches!(self, Tile::Grass | Tile::Floor | Tile::Door | Tile::Farm | Tile::Crop | Tile::Bed | Tile::Chair)
    }

    /// Only bare floor can be built on.
    pub fn buildable(self) -> bool { self == Tile::Floor }

    /// Can be dug out.
    pub fn diggable(self) -> bool { matches!(self, Tile::Rock | Tile::Ore) }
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
