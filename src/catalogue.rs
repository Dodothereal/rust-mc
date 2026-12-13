//! The elementary units of the world. The enum's ordinal is only a local GPU
//! layer index; save files use the names, so extending the palette is safe.
use serde::{Deserialize, Serialize};

macro_rules! catalogue {
    ( $( $id:ident : $name:literal $hex:literal $class:ident $time:literal );+ $(;)? ) => {
        #[repr(u8)]
        #[derive(Copy, Clone, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
        pub enum Kind { #[default] Air, $($id),+ }
        pub const ALL: &[Kind] = &[Kind::Air, $(Kind::$id),+];
        impl Kind {
            pub const fn name(self) -> &'static str { match self { Self::Air => "Air", $(Self::$id=>$name),+ } }
            pub const fn color(self) -> u32 { match self { Self::Air=>0xffffff, $(Self::$id=>$hex),+ } }
            pub const fn class(self) -> Class { match self { Self::Air=>Class::Empty, $(Self::$id=> Class::$class),+ } }
            pub const fn hardness(self) -> f32 { match self { Self::Air=>0.0, $(Self::$id=>$time),+ } }
        }
    }
}

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum Class {
    Empty,
    Ground,
    Soft,
    Stone,
    Wood,
    Leaf,
    Plant,
    Liquid,
    Core,
    Instrument,
    Food,
    Supply,
}

catalogue! {
    Sward: "Sea grass" 0x94b65f Ground 0.48;
    Turf: "Fern turf" 0x4c9a69 Ground 0.48;
    Loam: "Red earth" 0xa8684f Soft 0.4;
    Ochre: "Ochre clay" 0xc07b53 Soft 0.55;
    Sand: "Shell sand" 0xf0cd92 Soft 0.35;
    Shingle: "Shingle" 0xa7a093 Soft 0.42;
    Limestone: "Limestone" 0xd1ae87 Stone 1.45;
    Slate: "Blue slate" 0x637181 Stone 1.8;
    Basalt: "Basalt" 0x474059 Stone 2.2;
    Vein: "Native copper" 0xce8251 Stone 2.1;
    Amber: "Sunstone" 0xfb9d43 Stone 1.05;
    Tide: "Brine" 0x39b6c8 Liquid 0.0;
    Cedar: "Cedar" 0x85513a Wood 0.96;
    Birch: "Salt birch" 0xe9d2ac Wood 0.85;
    Needles: "Cedar spray" 0x387761 Leaf 0.18;
    Leaves: "Pear leaves" 0x83a846 Leaf 0.18;
    Blossom: "Dawn bloom" 0xee8990 Leaf 0.18;
    Rush: "Rush" 0x9cb548 Plant 0.13;
    Fern: "Sword fern" 0x529662 Plant 0.14;
    Poppy: "Sun cups" 0xfd6f36 Plant 0.14;
    Flax: "Star flax" 0xa2acd9 Plant 0.14;
    Bush: "Roseberries" 0xa93f3b Plant 0.23;
    Glowcap: "Lantern cap" 0x7ae1e2 Plant 0.19;
    Glint: "Blue crystal" 0x57dadd Stone 1.15;
    Fossil: "Glass marble" 0x7771a4 Stone 1.6;
    Velvet: "Night moss" 0x479c9a Ground 0.45;
    Coral: "Bell coral" 0xff7859 Leaf 0.24;
    Cap: "Parasol" 0x7d67bc Leaf 0.3;
    Stalk: "Fungus stem" 0xb1b5b4 Wood 0.56;
    Cloud: "Chalkstone" 0xefaeb0 Stone 1.3;
    Pearl: "Wind opal" 0xfbd1ff Stone 1.0;
    Frost: "Dawn turf" 0xf3b665 Ground 0.45;
    Starleaf: "Moon leaves" 0xe6e1bb Leaf 0.23;
    Boards: "Timber" 0xb57b46 Wood 0.63;
    Ivory: "Birch plank" 0xe5b679 Wood 0.59;
    Tile: "Copper tile" 0xb05037 Stone 0.85;
    Green: "Verdigris" 0x408878 Stone 0.84;
    Masonry: "Bonded stone" 0xb29c84 Stone 1.1;
    Lamp: "Sun lantern" 0xffbd59 Wood 0.42;
    Beacon: "Tidebell" 0xf2bc59 Core 0.0;
    Bed: "Deep strata" 0x2d233b Core 0.0;
    Loom: "Spindle" 0x93603c Wood 0.68;
    Store: "Coffer" 0x9b5430 Wood 0.72;
    Hearth: "Kiln" 0x613f37 Stone 1.25;
    Path: "Packed path" 0xbc8546 Soft 0.4;
    Brick: "Sun brick" 0xb55b43 Stone 0.87;
    Indigo: "Indigo cloth" 0x36557e Soft 0.3;
    Saffron: "Saffron cloth" 0xe6962c Soft 0.3;
    Sail: "Sailcloth" 0xf4deb7 Soft 0.3;
    Ax: "Adze" 0xd8824b Instrument 0.0;
    Pick: "Geologist’s pick" 0xe9a259 Instrument 0.0;
    Spade: "Beach spade" 0xcdcabb Instrument 0.0;
    Reed: "Tuning fork" 0x7ef1d4 Instrument 0.0;
    Berry: "Roseberry" 0xe55c4f Food 0.0;
    Meal: "Sun cake" 0xeeac5d Food 0.0;
    Flute: "Pearl whistle" 0xf0d4db Instrument 0.0;
    Fibre: "Bast fibre" 0xe6c984 Supply 0.0;
    Bar: "Copper strip" 0xe68c55 Supply 0.0;
    Ribbon: "Braid" 0xe6b351 Supply 0.0;
    Prism: "Prism" 0x6be3d3 Supply 0.0;
    SeaGlass: "Sea glass" 0x4abdbc Stone 0.48;
    MilkGlass: "Moon glass" 0xffc48a Stone 0.48;
    Seedling: "Berry seedling" 0x96bc54 Plant 0.1;
    BerryBloom: "Berry flower" 0xffc3cf Plant 0.15;
    Skiff: "Folding skiff" 0xeb8049 Instrument 0.0;
    Coil: "Copper coil" 0xbc7544 Stone 0.5;
    Tap: "Throw switch" 0xc36a37 Wood 0.47;
    Tread: "Foot pedal" 0xb87f48 Wood 0.47;
    Rotor: "Tide clock" 0x327883 Wood 0.52;
    Pipe: "Reed pipe" 0xa96434 Wood 0.54;
    Lens: "Signal lens" 0x55aca6 Stone 0.48;
    Iris: "Lattice lift" 0x397168 Wood 0.71;
    Picker: "Picking arm" 0xb25445 Wood 0.64;
    LensOn: "Signal lens" 0xffc465 Stone 0.48;
    IrisOpen: "Lattice lift" 0x477f83 Wood 0.71;
    Grips: "Tidal grips" 0x4ab3a4 Instrument 0.0;
    Chute: "Timber chute" 0xb8753b Wood 0.66;
    Reel: "Joiner’s reel" 0x54dbc5 Instrument 0.0;
    Bunk: "Lantern berth" 0xd27554 Wood 0.72;
    Bellglass: "Bellglass" 0x78cad0 Stone 0.35;
    SaltAshlar: "Salt ashlar" 0xd5c8ae Stone 1.17;
    HarborStone: "Harbour stone" 0x74808a Stone 1.38;
    RoseBond: "Rose bond" 0xc98e72 Stone 0.95;
    BlackBrick: "Kiln brick" 0x483e46 Stone 1.26;
    ShellRender: "Shell plaster" 0xf1dfbd Stone 0.71;
    DuneRender: "Dune plaster" 0xe7a760 Stone 0.71;
    Juniper: "Tarred plank" 0x503635 Wood 0.78;
    Decking: "Limewashed board" 0xd2b78f Wood 0.58;
    Herringbone: "Herringbone" 0xac6a3b Wood 0.55;
    TimberFrame: "Crossbeam" 0x976548 Wood 0.84;
    RushThatch: "Reed thatch" 0xc2904f Soft 0.38;
    RushMat: "Woven rush" 0xb7a560 Soft 0.29;
    RopeBale: "Hawser bale" 0xcc9d65 Soft 0.36;
    FiredScale: "Clay scallops" 0xb74e33 Stone 0.83;
    LagoonScale: "Teal scallops" 0x277b78 Stone 0.83;
    SlateScale: "Slate scallops" 0x39435f Stone 0.9;
    BrassPlate: "Bell brass" 0xd6a24f Stone 1.03;
    RivetedIron: "Rivet plate" 0x4c5868 Stone 1.16;
    Celadon: "Celadon" 0x95c1a8 Stone 0.77;
    CobaltRose: "Cobalt rosette" 0x537a9d Stone 0.73;
    CompassInlay: "Compass inlay" 0xa78557 Stone 0.86;
    Madder: "Madder cloth" 0xb43b46 Soft 0.29;
    JadeLoom: "Jade damask" 0x308679 Soft 0.29;
    Ikat: "Sunburst ikat" 0xbf6544 Soft 0.29;
    PearlShade: "Honey lantern" 0xffc767 Stone 0.49;
    BlueShade: "Pool lantern" 0x58ccc9 Stone 0.49;
    Bookcase: "Chart shelf" 0x86523c Wood 0.73;
    Marquetry: "Star marquetry" 0x925332 Wood 0.62;
    Bench: "Joiner's bench" 0xa26448 Wood 0.72;
    Oilcap: "Oilskin cap" 0xf0af45 Instrument 0.0;
    Slicker: "Storm coat" 0xe9a136 Instrument 0.0;
    Waders: "Reef waders" 0x4d817f Instrument 0.0;
    Boots: "Deck boots" 0xa15a38 Instrument 0.0;
}

use Kind::*;
impl Kind {
    /// Powered variants belong in terrain only, never on a shelf or in a recipe.
    pub const fn article(self) -> Kind {
        match self {
            LensOn => Lens,
            IrisOpen => Iris,
            _ => self,
        }
    }
    pub const fn device(self) -> bool {
        matches!(
            self.article(),
            Coil | Tap | Tread | Rotor | Pipe | Lens | Iris | Picker | Chute
        )
    }
    pub const fn solid(self) -> bool {
        !matches!(self, IrisOpen)
            && !matches!(
                self.class(),
                Class::Empty
                    | Class::Liquid
                    | Class::Plant
                    | Class::Instrument
                    | Class::Food
                    | Class::Supply
            )
    }
    pub const fn canopy(self) -> bool {
        matches!(self.class(), Class::Leaf)
    }
    pub const fn sprig(self) -> bool {
        matches!(self.class(), Class::Plant)
    }
    pub const fn opaque(self) -> bool {
        self.solid() && !self.canopy() && !matches!(self, Bellglass)
    }
    /// Dense leaf canopy and the clear panes both shed water. A moving
    /// iris in the open position, cut flowers and crops do not.
    pub const fn sheds_rain(self) -> bool {
        self.solid() || matches!(self, Tide)
    }
    pub const fn placeable(self) -> bool {
        (self.solid() || self.sprig() || matches!(self, IrisOpen))
            && !matches!(self.class(), Class::Core)
    }
    /// Dressed roofing, decorated panels and spun cloth used in the outer ports.
    pub const fn worked(self) -> bool {
        (self as u8) >= SaltAshlar as u8 && (self as u8) <= Marquetry as u8
    }
    pub const fn glow(self) -> u8 {
        match self {
            Amber => 7,
            Lamp | LensOn => 15,
            PearlShade | BlueShade => 12,
            SeaGlass => 11,
            MilkGlass => 10,
            Glint => 10,
            Pearl => 9,
            Beacon => 15,
            Glowcap => 9,
            Hearth => 7,
            _ => 0,
        }
    }
    pub const fn stack(self) -> u16 {
        if matches!(self.class(), Class::Instrument) {
            1
        } else {
            64
        }
    }
    pub const fn needs_pick(self) -> bool {
        matches!(self, Amber | Vein | Glint | Pearl)
    }
    pub const fn life(self) -> u16 {
        match self {
            Pick => 170,
            Ax => 135,
            Spade => 150,
            Oilcap => 80,
            Slicker => 145,
            Waders => 120,
            Boots => 90,
            _ => 0,
        }
    }
    pub const fn dig_speed(self, tool: Kind) -> f32 {
        match (self.class(), tool) {
            (Class::Stone, Pick) | (Class::Soft | Class::Ground, Spade) | (Class::Wood, Ax) => 4.5,
            (Class::Leaf, Ax) => 2.0,
            _ => 1.0,
        }
    }
    pub const fn loot(self) -> (Self, u16) {
        match self {
            Bush => (Berry, 3),
            Seedling | BerryBloom => (Berry, 1),
            Rush => (Fibre, 2),
            _ => (self.article(), 1),
        }
    }
    pub const fn hint(self) -> &'static str {
        match self {
            Pick => "Cuts stone and mineral veins quickly.",
            Ax => "Fells cedar and birch. Best on timber.",
            Spade => "Lifts soil, sand and turf quickly.",
            Reed => "Ring at any tidebell to cross the seam.",
            Flute => "Call the flock and learn the channel song.",
            Skiff => "In open water, right-click to launch or fold. M for chart.",
            Grips => "Hold W + Space into rock or soil to climb ashore.",
            Berry => "Eat for 3 hunger. Shift + right-click soil to plant.",
            Bush => "F harvests three berries and leaves new shoots.",
            SaltAshlar | HarborStone | RoseBond | BlackBrick => {
                "Cut masonry with recessed joints and dressed edges."
            }
            ShellRender | DuneRender => "Trowelled lime, for a seamless wall.",
            Juniper | Decking | Herringbone => "Fitted timber. Lay as a floor or turn into a wall.",
            TimberFrame => "A lap joint above and a salt-plaster crossbrace below.",
            RushThatch | RushMat | RopeBale => {
                "Woven at the spindle. Break it quickly with a spade."
            }
            FiredScale | LagoonScale | SlateScale => {
                "Overlapping kiln tiles. Lay in stepped roof courses."
            }
            BrassPlate | RivetedIron => "Weathered plate salvaged from the furnace yards.",
            Celadon | CobaltRose => "A fired glaze for a bath or a tiled courtyard.",
            CompassInlay => "Eight-point stone inlay. Marks the public way.",
            Madder | JadeLoom | Ikat => "Dyed sailcloth from the looms of Dyer’s Row.",
            PearlShade | BlueShade => "A luminous cut-glass lantern for a room or path.",
            Bookcase => "Shelves of bound charts. Use a coffer for storage.",
            Marquetry => "Contrasting veneers form a folded eight-point star.",
            Seedling | BerryBloom => "Rain, nearby water and moths speed up growth.",
            Meal => "A warm ration. Restores 9 hunger.",
            Loom => "Stand beside it to weave cloth and instruments.",
            Store => "Place to store materials near your settlement.",
            Hearth => "Load a batch, close your kit, collect near the kiln.",
            Bench => "Set down, then right-click for a nine-cell worktop.",
            Oilcap => "Headwear. Takes 8% off incoming damage.",
            Slicker => "Outerwear. Takes 16% off incoming damage.",
            Waders => "Legwear. Takes 12% off incoming damage.",
            Boots => "Footwear. Takes 4% off incoming damage.",
            SeaGlass | MilkGlass => "Decorative glass. A lasting source of light.",
            Bellglass => "A clear roof. Passes sunlight and keeps rain off the soil.",
            Amber => "Warm even at night. Cut it with the pick.",
            Pearl => "Hums in the high orchards.",
            Glint => "Cold to the touch. Lights the caves.",
            Lamp => "Casts amber light onto nearby stone.",
            Beacon => "Play a tuning fork here to cross worlds.",
            Prism => "The joined voices of three shores.",
            Coil => "Conducts across 12 coils, through faces. J for plans.",
            Tap => "Press F to switch a circuit on or off.",
            Tread => "Stand on the pedal to power its neighbours.",
            Rotor => "A repeating pulse. F changes the period.",
            Pipe => "F changes pitch. Shift + F moves the beat.",
            Lens | LensOn => "Glows on a live circuit. Light travels through air.",
            Iris | IrisOpen => "Stack two. A pulse opens the whole column.",
            Picker => "Put by a coffer. Each pulse picks a ripe bush.",
            Chute => "Pulse the first chute. F turns. Shift F sorts.",
            Reel => "Lay spans · F turn, Shift F rise, X stock.",
            Bunk => "Shelter by a lantern · F to set a return.",
            _ => match self.class() {
                Class::Stone => "Mineral. Place it or cut with the pick.",
                Class::Leaf => "A dense canopy for your garden.",
                Class::Plant => "A living sample from the islands.",
                Class::Wood => "Building timber. Work it with the adze.",
                Class::Ground | Class::Soft => "A building material shaped by the tide.",
                _ => "Keep this for your next recipe.",
            },
        }
    }
}

#[derive(Debug, Clone, Copy)]
pub struct Pattern {
    pub product: Kind,
    pub count: u16,
    pub parts: &'static [(Kind, u16)],
    pub near: Kind,
}
macro_rules! patterns {
    ($($kind:ident $qty:literal $( @ $station:ident )? => $($need:ident $n:literal),+;)+) => {
        pub const RECIPES: &[Pattern] = &[$(Pattern {product:$kind,count:$qty,parts:&[$(($need,$n)),+],near:patterns!(@near $($station)?)}),+];
    };
    (@near $station:ident)=>{$station}; (@near)=>{Air};
}
patterns! {
    Boards 4 => Cedar 1;
    Ivory 4 => Birch 1;
    Boards 3 => Stalk 1;
    Ribbon 1 => Fibre 2;
    Lamp 3 => Boards 1, Amber 1;
    Loom 1 => Boards 4, Ribbon 1;
    Ax 1 => Boards 2, Limestone 2;
    Pick 1 => Boards 2, Limestone 3;
    Spade 1 => Boards 1, Limestone 1;
    Store 1 => Boards 5, Ribbon 1;
    Hearth 1 => Limestone 5, Amber 1;
    Reed 1 => Boards 2, Amber 1, Ribbon 1;
    Masonry 4 => Limestone 3, Sand 1;
    Path 4 => Sand 2, Loam 2;
    Brick 6 @ Hearth => Ochre 3, Loam 1;
    Bar 3 @ Hearth => Vein 1;
    Green 4 @ Hearth => Bar 1, Glint 1;
    Tile 5 @ Hearth => Bar 2;
    Saffron 5 @ Loom => Ribbon 1, Poppy 1;
    Indigo 5 @ Loom => Ribbon 1, Flax 1;
    Sail 6 @ Loom => Ribbon 2;
    Meal 3 @ Hearth => Berry 5, Poppy 1;
    Prism 1 @ Loom => Pearl 1, Glint 1, Amber 1;
    Flute 1 @ Loom => Prism 1, Bar 1;
    Sward 2 => Loam 2, Fibre 1;
    Turf 2 => Sward 2, Fern 1;
    Velvet 2 => Turf 2, Glowcap 1;
    Frost 2 => Sward 2, Starleaf 1;
    Shingle 3 => Slate 2, Sand 1;
    Lamp 4 => Stalk 1, Glint 1;
    Boards 3 => Ivory 3;
    Limestone 2 => Slate 3;
    Skiff 1 @ Loom => Boards 4, Sail 2, Bar 1;
    Coil 16 @ Loom => Bar 1;
    Tap 1 @ Loom => Coil 1;
    Tread 1 @ Loom => Coil 1, Boards 1;
    Rotor 1 @ Loom => Coil 2, Lamp 1;
    Pipe 1 @ Loom => Coil 2;
    Lens 1 @ Loom => Coil 1, Lamp 1;
    Iris 2 @ Loom => Coil 1, Boards 2;
    Picker 1 @ Loom => Coil 3, Boards 1;
    Grips 1 @ Loom => Green 1;
    Coil 4 @ Loom => Green 1;
    Chute 4 @ Loom => Coil 1, Boards 2;
    Reel 1 @ Loom => Boards 2, Ribbon 1;
    Bunk 1 @ Loom => Boards 2, Sail 1, Ribbon 1;
    Bellglass 6 @ Hearth => Sand 2, Limestone 1;
    SaltAshlar 6 => Limestone 4, Sand 1;
    HarborStone 6 => Slate 3, Limestone 2;
    RoseBond 6 => Brick 3, Limestone 1;
    BlackBrick 6 @ Hearth => Slate 2, Ochre 2;
    ShellRender 8 => Sand 3, Limestone 2, Fibre 1;
    DuneRender 8 => ShellRender 4, Ochre 2;
    Juniper 6 @ Hearth => Boards 4, Loam 1;
    Decking 6 => Boards 3, Limestone 1;
    Herringbone 6 => Boards 2, Ivory 2;
    TimberFrame 6 => Juniper 2, ShellRender 2;
    RushThatch 6 @ Loom => Fibre 4;
    RushMat 6 @ Loom => Fibre 3, Ribbon 1;
    RopeBale 4 @ Loom => Ribbon 3;
    FiredScale 8 @ Hearth => Brick 3, Ochre 1;
    LagoonScale 8 @ Hearth => Brick 3, Green 1;
    SlateScale 8 @ Hearth => Brick 3, Slate 1;
    BrassPlate 6 @ Hearth => Bar 2, Amber 1;
    RivetedIron 6 @ Hearth => Bar 2, Slate 1;
    Celadon 6 @ Hearth => Ochre 2, Green 1, Sand 1;
    CobaltRose 6 @ Hearth => ShellRender 2, Flax 1, Sand 1;
    CompassInlay 4 => SaltAshlar 2, Slate 1, Bar 1;
    Madder 6 @ Loom => Sail 3, Berry 2;
    JadeLoom 6 @ Loom => Sail 3, Fern 2;
    Ikat 6 @ Loom => Madder 2, Indigo 1, Ribbon 1;
    PearlShade 3 @ Hearth => Bellglass 2, Amber 1;
    BlueShade 3 @ Hearth => Bellglass 2, Glint 1;
    Bookcase 3 => Boards 3, Sail 2, Ribbon 1;
    Marquetry 4 => Juniper 2, Ivory 2, Bar 1;
    Bench 1 => Boards 4;
    Oilcap 1 => Fibre 2, Boards 1;
    Slicker 1 => Ribbon 2, Fibre 2;
    Waders 1 => Ribbon 1, Fibre 2, Fern 1;
    Boots 1 => Boards 2, Fibre 1;
}

#[cfg(test)]
mod reachable {
    use super::*;
    use crate::{
        pack::{Pack, Stack},
        terrain::{BASE, Chunk, Realm, SEED, SIDE, TOP},
    };
    use glam::IVec2;
    use std::collections::HashSet;
    #[test]
    fn harvest_to_fern_turf() {
        let mut pack = Pack::blank();
        for plant in [Sward, Sward, Fern] {
            let (k, n) = plant.loot();
            assert!(pack.add(Stack::new(k, n)).empty());
        }
        let pattern = RECIPES.iter().find(|r| r.product == Turf).unwrap();
        assert_eq!(pack.make(pattern, false, false), 2);
        assert_eq!(pack.count(Turf), 2);
    }
    #[test]
    fn ingredients_and_stations_exist_in_expedition() {
        // Conservative availability test based on actual generated cells in
        // all three addressed landing regions, not the creative library.
        let mut known = HashSet::from([Air]);
        for realm in Realm::all() {
            for z in -2..=2 {
                for x in -2..=2 {
                    let c = Chunk::generate(IVec2::new(x, z), realm, SEED);
                    for i in 0..SIDE {
                        for j in 0..SIDE {
                            for y in BASE..TOP {
                                let block = c.at(i, y, j);
                                if block.hardness() > 0. {
                                    known.insert(block.loot().0);
                                }
                            }
                        }
                    }
                }
            }
        }
        loop {
            let before = known.len();
            for r in RECIPES {
                if known.contains(&r.near) && r.parts.iter().all(|(k, _)| known.contains(k)) {
                    known.insert(r.product);
                }
            }
            if known.len() == before {
                break;
            }
        }
        for r in RECIPES {
            assert!(
                known.contains(&r.near),
                "No source of {:?} for {:?}",
                r.near,
                r.product
            );
            for (k, _) in r.parts {
                assert!(known.contains(k), "No source of {k:?} for {:?}", r.product);
            }
        }
    }
}
