use super::{Cell, Direction, GhostKind, PelletBits, Position, CELLS};

pub(super) const V3: Rules = Rules::new(
    3,
    "tapeout-logo-v1",
    &V3_ROWS,
    27,
    (1, 10),
    &[(13, 1, GhostKind::Dash, 0), (25, 10, GhostKind::Jump, 0)],
    None,
);

pub(super) const V4: Rules = Rules::new(
    4,
    "tapeout-logo-v2",
    &V4_ROWS,
    19,
    (1, 13),
    &[
        (10, 1, GhostKind::Dash, 0),
        (15, 13, GhostKind::Intercept, 0),
        (10, 13, GhostKind::Dash, 36),
        (3, 11, GhostKind::Intercept, 72),
    ],
    Some(33),
);

pub(super) const V5: Rules = Rules {
    version: 5,
    points_per_second: 10,
    ..V4
};

pub(super) const V6: Rules = Rules {
    version: 6,
    rewind_ticks: None,
    rewind_step_ms: Some(500),
    clear_bonus: 0,
    ..V5
};

pub(super) const V7: Rules = Rules { version: 7, ..V6 };
pub(super) const V8: Rules = Rules { version: 8, ..V7 };

// The immutable published logo corridor layout.
const V3_ROWS: [&str; 21] = [
    "###########################",
    "#o...........G............#",
    "#.###########.###########.#",
    "#.###########.###########.#",
    "#......####.....####......#",
    "#.##.#..###.#.#.###..#.##.#",
    "#.##.##..##.#.#.##..##.##.#",
    "#.##...#....#o#....#...##.#",
    "#.##.#.##..##.##..##.#.##.#",
    "#.##.#.###.##.##.###.#.##.#",
    "#P.......................G#",
    "#.##.#.###.##.##.###.#.##.#",
    "#.##.#.##..##.##..##.#.##.#",
    "#.##...#....#.#....#...##.#",
    "#.##.##..##.#.#.##..##.##.#",
    "#.##.#..###.#.#.###..#.##.#",
    "#...o..####.....####......#",
    "#.###########.###########.#",
    "#.###########.###########.#",
    "#........................o#",
    "###########################",
];

// Empty floor connects the shorter collectible routes.
const V4_ROWS: [&str; 15] = [
    "###################",
    "#o....#...G...   .#",
    "#.##. #.##.###.##.#",
    "#...   .#... #...o#",
    "###.###.#.## #.#.##",
    "#...#.... #....#  #",
    "#.###.###.#.#### ##",
    "T...  #... .......T",
    "### #.#.### #.##.##",
    "#...#... .# #.....#",
    "#.######. #.#.###.#",
    "#..G.. . ...#.#...#",
    "#.##.## ###.#.#.#.#",
    "#P..o #.. G...#G.o#",
    "###################",
];

#[derive(Clone, Copy)]
pub(super) struct Rules {
    pub version: u8,
    pub map: &'static str,
    pub rows: &'static [&'static str],
    width: usize,
    pub player_start: Cell,
    spawns: &'static [(usize, usize, GhostKind, u16)],
    pub pellets: PelletBits,
    pub total: u16,
    pub rewind_ticks: Option<u16>,
    pub rewind_step_ms: Option<u16>,
    pub points_per_second: u32,
    pub clear_bonus: u32,
}

impl Rules {
    const fn new(
        version: u8,
        map: &'static str,
        rows: &'static [&'static str],
        width: usize,
        player: (usize, usize),
        spawns: &'static [(usize, usize, GhostKind, u16)],
        rewind_ticks: Option<u16>,
    ) -> Self {
        let mut pellets = [0; CELLS.div_ceil(64)];
        let mut total = 0;
        let mut cell = 0;
        while cell < width * rows.len() {
            if matches!(rows[cell / width].as_bytes()[cell % width], b'.' | b'o') {
                pellets[cell / 64] |= 1 << (cell % 64);
                total += 1;
            }
            cell += 1;
        }
        Self {
            version,
            map,
            rows,
            width,
            player_start: (player.1 * width + player.0) as Cell,
            spawns,
            pellets,
            total,
            rewind_ticks,
            rewind_step_ms: None,
            points_per_second: 5,
            clear_bonus: 1000,
        }
    }

    pub fn ghost(self, index: usize) -> (Cell, GhostKind, u16) {
        let (x, y, kind, unlock_score) = self.spawns[index];
        (self.cell(x, y), kind, unlock_score)
    }

    fn cell(self, x: usize, y: usize) -> Cell {
        (y * self.width + x) as Cell
    }

    pub fn position(self, cell: Cell) -> Position {
        Position {
            x: (usize::from(cell) % self.width) as i8,
            y: (usize::from(cell) / self.width) as i8,
        }
    }

    pub fn symbol(self, cell: Cell) -> u8 {
        let cell = usize::from(cell);
        self.rows[cell / self.width].as_bytes()[cell % self.width]
    }

    pub fn offset(self, cell: Cell, direction: Direction, length: i8) -> Option<Cell> {
        let Position { x, y } = self.position(cell);
        let (x, y) = match direction {
            Direction::Up => (x, y - length),
            Direction::Right => (x + length, y),
            Direction::Down => (x, y + length),
            Direction::Left => (x - length, y),
        };
        ((0..self.width as i8).contains(&x) && (0..self.rows.len() as i8).contains(&y))
            .then(|| self.cell(x as usize, y as usize))
    }

    pub fn step(self, cell: Cell, direction: Direction) -> Option<Cell> {
        let next = self.offset(cell, direction, 1).or_else(|| {
            if self.symbol(cell) != b'T' {
                return None;
            }
            let Position { x, y } = self.position(cell);
            let across = match direction {
                Direction::Left if x == 0 => self.cell(self.width - 1, y as usize),
                Direction::Right if x as usize == self.width - 1 => self.cell(0, y as usize),
                _ => return None,
            };
            (self.symbol(across) == b'T').then_some(across)
        })?;
        (self.symbol(next) != b'#').then_some(next)
    }
}
