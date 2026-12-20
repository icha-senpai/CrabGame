use crate::{Draw, calendar::WorldDraw, catalog::DATA};
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum Enigma {
    Deduction {
        culprit: usize,
        places: Vec<usize>,
        items: Vec<usize>,
        clues: Vec<Clue>,
    },
    Cipher {
        letter: String,
        word: String,
        dials: Vec<i8>,
    },
    Beam {
        source: usize,
        target: [i32; 2],
        grid: Vec<Vec<char>>,
        solution: Vec<Vec<char>>,
    },
    Astrolabe {
        rings: Vec<Vec<String>>,
        at: Vec<usize>,
        target: Vec<String>,
        drag: usize,
        turns: u64,
    },
    Balance {
        coins: usize,
        weighs: usize,
        either: bool,
        fake: usize,
        heavy: bool,
        log: Vec<Weighing>,
    },
    Echo {
        runes: usize,
        seq: Vec<usize>,
    },
}
#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
#[serde(rename_all = "snake_case", tag = "kind")]
pub enum Clue {
    Place {
        suspect: usize,
        place: usize,
        yes: bool,
    },
    Item {
        suspect: usize,
        item: usize,
        yes: bool,
    },
    Pair {
        place: usize,
        item: usize,
        yes: bool,
    },
}
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Weighing {
    pub left: Vec<usize>,
    pub right: Vec<usize>,
    pub result: i8,
}
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "snake_case", tag = "kind", content = "value")]
pub enum Answer {
    Index(usize),
    Word(String),
    Arrange,
    Runestones(Vec<usize>),
}

impl Enigma {
    pub(crate) fn new(kind: &str, rng: &mut WorldDraw, level: usize) -> Result<Self, String> {
        let r = &DATA.guilds;
        Ok(match kind {
            "deduction" => deduction(rng, level),
            "cipher" => {
                let dials = (0..if level == 2 { 3 } else { 1 })
                    .map(|_| rng.integer([1, 25]) as i8)
                    .collect::<Vec<_>>();
                let message = &r.cipher_messages[index(rng, r.cipher_messages.len())];
                let [word, full] = &r.cipher_words[index(rng, r.cipher_words.len())];
                let letter = dial_text(&plain(&message.replace("{word}", full)), &dials);
                Self::Cipher {
                    letter,
                    word: word.clone(),
                    dials,
                }
            }
            "beam" => beam(rng, level).ok_or("Couldn't prepare a lens puzzle. Try again.")?,
            "astrolabe" => {
                let n = 3 + level;
                let rings = (0..n)
                    .map(|_| shuffled(r.ring_symbols.clone(), rng))
                    .collect::<Vec<_>>();
                let mut at = (0..n)
                    .map(|_| index(rng, r.ring_symbols.len()))
                    .collect::<Vec<_>>();
                let target = rings
                    .iter()
                    .zip(&at)
                    .map(|(ring, &i)| ring[i].clone())
                    .collect::<Vec<_>>();
                loop {
                    for _ in 0..6 + level * 6 {
                        let k = index(rng, n);
                        let dir = if rng.unit() < 0.5 { 1 } else { -1 };
                        turn(&mut at, k, level, dir, r.ring_symbols.len());
                    }
                    if rings
                        .iter()
                        .zip(&at)
                        .zip(&target)
                        .any(|((ring, &i), want)| &ring[i] != want)
                    {
                        break;
                    }
                }
                Self::Astrolabe {
                    rings,
                    at,
                    target,
                    drag: level,
                    turns: 0,
                }
            }
            "balance" => {
                let b = &r.balance[level];
                Self::Balance {
                    coins: b.coins,
                    weighs: b.weighs,
                    either: b.either,
                    fake: index(rng, b.coins),
                    heavy: !b.either || rng.unit() < 0.5,
                    log: vec![],
                }
            }
            "echo" => {
                let b = &r.rune_recall[level];
                Self::Echo {
                    runes: b.runes,
                    seq: (0..b.length).map(|_| index(rng, b.runes)).collect(),
                }
            }
            _ => return Err("Unknown guild enigma.".into()),
        })
    }
    pub fn right(&self, answer: &Answer) -> bool {
        match (self, answer) {
            (Self::Deduction { culprit, .. }, Answer::Index(i)) => i == culprit,
            (Self::Cipher { word, .. }, Answer::Word(w)) => plain(w) == plain(word),
            (
                Self::Beam {
                    grid,
                    source,
                    target,
                    ..
                },
                Answer::Arrange,
            ) => trace(grid, *source).1 == Some(*target),
            (
                Self::Astrolabe {
                    rings, at, target, ..
                },
                Answer::Arrange,
            ) => rings
                .iter()
                .zip(at)
                .zip(target)
                .all(|((ring, &i), want)| &ring[i] == want),
            (Self::Balance { fake, .. }, Answer::Index(i)) => i == fake,
            (Self::Echo { seq, .. }, Answer::Runestones(input)) => input == seq,
            _ => false,
        }
    }
    pub(crate) fn can_answer(&self, answer: &Answer) -> bool {
        match (self, answer) {
            (Self::Deduction { places, .. }, Answer::Index(i)) => *i < places.len(),
            (Self::Balance { coins, .. }, Answer::Index(i)) => *i < *coins,
            (Self::Cipher { .. }, Answer::Word(w)) => !w.is_empty() && w.len() <= 80,
            (Self::Echo { seq, runes }, Answer::Runestones(input)) => {
                input.len() == seq.len() && input.iter().all(|&i| i < *runes)
            }
            (Self::Beam { .. } | Self::Astrolabe { .. }, Answer::Arrange) => true,
            _ => false,
        }
    }
    pub(crate) fn rearrange(
        &mut self,
        row: usize,
        col: usize,
        dir: i8,
        held: &BTreeSet<usize>,
    ) -> bool {
        match self {
            Self::Beam { grid, .. } => {
                let n = grid.len();
                if row >= n || col >= n || held.contains(&(row * n + col)) {
                    return false;
                }
                let cell = &mut grid[row][col];
                *cell = match *cell {
                    '/' => '\\',
                    '\\' => '/',
                    _ => return false,
                };
                true
            }
            Self::Astrolabe {
                rings,
                at,
                drag,
                turns,
                ..
            } if row < rings.len() && matches!(dir, -1 | 1) => {
                turn(at, row, *drag, dir, rings[row].len());
                *turns += 1;
                true
            }
            _ => false,
        }
    }
    pub(crate) fn weigh(&mut self, left: Vec<usize>, right: Vec<usize>) -> bool {
        let Self::Balance {
            log,
            weighs,
            fake,
            heavy,
            coins,
            ..
        } = self
        else {
            return false;
        };
        if left.is_empty()
            || left.len() != right.len()
            || log.len() >= *weighs
            || left.iter().chain(&right).any(|i| i >= coins)
            || left.iter().chain(&right).collect::<BTreeSet<_>>().len() != left.len() + right.len()
        {
            return false;
        }
        let side = (i8::from(right.contains(fake)) - i8::from(left.contains(fake)))
            * if *heavy { 1 } else { -1 };
        log.push(Weighing {
            left,
            right,
            result: side,
        });
        true
    }
    pub(crate) fn retry(&mut self, seed: i64, tries: u64) {
        match self {
            Self::Balance {
                coins, fake, log, ..
            } => {
                log.clear();
                *fake = index(&mut WorldDraw::new(seed + tries as i64), *coins);
            }
            Self::Echo { runes, seq } => {
                let mut rng = WorldDraw::new(seed + 31 * (tries as i64 + 1));
                for n in seq {
                    *n = index(&mut rng, *runes);
                }
            }
            _ => {}
        }
    }
}
pub(crate) fn index(draw: &mut impl Draw, n: usize) -> usize {
    draw.integer([0, n as u64 - 1]) as usize
}
pub(crate) fn shuffled<T>(mut items: Vec<T>, draw: &mut impl Draw) -> Vec<T> {
    for i in (1..items.len()).rev() {
        items.swap(i, index(draw, i + 1));
    }
    items
}
fn plain(text: &str) -> String {
    text.to_uppercase()
        .chars()
        .filter(|c| c.is_ascii_uppercase() || *c == ' ')
        .collect::<String>()
        .split_ascii_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
}
pub fn dial_text(text: &str, dials: &[i8]) -> String {
    if dials.is_empty() {
        return text.into();
    }
    let mut i = 0;
    text.bytes()
        .map(|b| {
            if !b.is_ascii_uppercase() {
                return b as char;
            }
            let offset = dials[i % dials.len()];
            i += 1;
            (b'A' + ((b - b'A') as i8 + offset).rem_euclid(26) as u8) as char
        })
        .collect()
}
fn deduction(draw: &mut impl Draw, level: usize) -> Enigma {
    let n = 3 + level;
    let p = shuffled((0..n).collect(), draw);
    let i = shuffled((0..n).collect(), draw);
    let culprit = index(draw, n);
    let mut pool = vec![];
    for s in 0..n {
        for place in 0..n {
            pool.push(Clue::Place {
                suspect: s,
                place,
                yes: p[s] == place,
            });
        }
        for item in 0..n {
            pool.push(Clue::Item {
                suspect: s,
                item,
                yes: i[s] == item,
            });
        }
    }
    for place in 0..n {
        for item in 0..n {
            pool.push(Clue::Pair {
                place,
                item,
                yes: (0..n).any(|s| p[s] == place && i[s] == item),
            });
        }
    }
    let direct = |c: &Clue| {
        matches!(
            c,
            Clue::Place { yes: true, .. } | Clue::Item { yes: true, .. }
        )
    };
    let order = if level == 0 {
        shuffled(pool, draw)
    } else {
        let (strong, weak): (Vec<_>, Vec<_>) = pool.into_iter().partition(direct);
        let mut order = shuffled(weak, draw);
        order.extend(shuffled(strong, draw));
        order
    };
    let mut perms = vec![];
    permute(&mut (0..n).collect::<Vec<_>>(), 0, &mut perms);
    let mut clues = vec![];
    for c in order {
        clues.push(c);
        if unique(&perms, &clues) {
            break;
        }
    }
    for j in (0..clues.len()).rev() {
        let c = clues.remove(j);
        if !unique(&perms, &clues) {
            clues.insert(j, c);
        }
    }
    Enigma::Deduction {
        culprit,
        places: p,
        items: i,
        clues: shuffled(clues, draw),
    }
}
fn permute(row: &mut [usize], start: usize, out: &mut Vec<Vec<usize>>) {
    if start == row.len() {
        out.push(row.to_vec());
        return;
    }
    for i in start..row.len() {
        row.swap(start, i);
        permute(row, start + 1, out);
        row.swap(start, i);
    }
}
// Count only up to two assignments: generation needs uniqueness, never the
// solution from the checker. All clues come from the sampled assignment.
fn unique(perms: &[Vec<usize>], clues: &[Clue]) -> bool {
    let mut found = false;
    for place in perms {
        if !clues.iter().all(|c| match *c {
            Clue::Place {
                suspect,
                place: p,
                yes,
            } => (place[suspect] == p) == yes,
            _ => true,
        }) {
            continue;
        }
        for item in perms {
            if !clues.iter().all(|c| match *c {
                Clue::Place { .. } => true,
                Clue::Item {
                    suspect,
                    item: i,
                    yes,
                } => (item[suspect] == i) == yes,
                Clue::Pair {
                    place: p,
                    item: i,
                    yes,
                } => place.iter().zip(item).any(|(&a, &b)| a == p && b == i) == yes,
            }) {
                continue;
            }
            if found {
                return false;
            }
            found = true;
        }
    }
    found
}
const STEP: [[i32; 2]; 4] = [[0, 1], [1, 0], [0, -1], [-1, 0]];
const SLASH: [usize; 4] = [3, 2, 1, 0];
const SLANT: [usize; 4] = [1, 0, 3, 2];
pub fn trace(grid: &[Vec<char>], source: usize) -> (BTreeSet<[usize; 2]>, Option<[i32; 2]>) {
    let n = grid.len() as i32;
    let (mut r, mut c, mut d) = (source as i32, -1, 0);
    let mut path = BTreeSet::new();
    for _ in 0..n * n * 4 {
        r += STEP[d][0];
        c += STEP[d][1];
        if r < 0 || c < 0 || r >= n || c >= n {
            return (path, Some([r, c]));
        }
        path.insert([r as usize, c as usize]);
        match grid[r as usize][c as usize] {
            '/' => d = SLASH[d],
            '\\' => d = SLANT[d],
            '#' => return (path, None),
            _ => {}
        }
    }
    (path, None)
}
fn beam(draw: &mut impl Draw, level: usize) -> Option<Enigma> {
    let n = 5 + level;
    for _ in 0..200 {
        let source = index(draw, n);
        let (mut r, mut c, mut d) = (source as i32, 0, 0);
        let mut grid = vec![vec!['.'; n]; n];
        let mut path = BTreeSet::new();
        let mut turns = 0;
        let mut ok = true;
        loop {
            if !path.insert([r as usize, c as usize]) {
                ok = false;
                break;
            }
            if (c > 0 || d != 0) && draw.unit() < 0.4 && turns < 3 + level * 2 {
                let nd = (d + if draw.unit() < 0.5 { 1 } else { 3 }) % 4;
                grid[r as usize][c as usize] = if SLASH[d] == nd { '/' } else { '\\' };
                d = nd;
                turns += 1;
            }
            r += STEP[d][0];
            c += STEP[d][1];
            if r < 0 || c < 0 || r >= n as i32 || c >= n as i32 {
                break;
            }
        }
        if !ok || turns < 2 + level || c < 0 {
            continue;
        }
        let target = [r, c];
        let free = (0..n)
            .flat_map(|r| (0..n).map(move |c| [r, c]))
            .filter(|a| !path.contains(a))
            .collect::<Vec<_>>();
        for (i, [r, c]) in shuffled(free, draw)
            .into_iter()
            .take(2 + level * 2)
            .enumerate()
        {
            grid[r][c] = if i % 3 == 2 {
                '#'
            } else if draw.unit() < 0.5 {
                '/'
            } else {
                '\\'
            };
        }
        let solution = grid.clone();
        for _ in 0..20 {
            for row in &mut grid {
                for ch in row.iter_mut().filter(|c| matches!(**c, '/' | '\\')) {
                    *ch = if draw.unit() < 0.5 { '/' } else { '\\' };
                }
            }
            if trace(&grid, source).1 != Some(target) {
                return Some(Enigma::Beam {
                    source,
                    target,
                    grid,
                    solution,
                });
            }
        }
    }
    None
}
fn turn(at: &mut [usize], from: usize, drag: usize, dir: i8, faces: usize) {
    let end = (from + drag + 1).min(at.len());
    for p in &mut at[from..end] {
        *p = (*p as i8 + dir).rem_euclid(faces as i8) as usize;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn generated_mirrors_are_unsolved_and_turn_to_the_expected_exit() {
        for level in 0..3 {
            let mut puzzle = Enigma::new("beam", &mut WorldDraw::new(193), level).unwrap();
            assert!(!puzzle.right(&Answer::Arrange));
            let Enigma::Beam { grid, solution, .. } = puzzle.clone() else {
                unreachable!()
            };
            for (r, row) in grid.iter().enumerate() {
                for (c, ch) in row.iter().enumerate() {
                    if *ch != solution[r][c] {
                        assert!(puzzle.rearrange(r, c, 1, &BTreeSet::new()));
                    }
                }
            }
            assert!(puzzle.right(&Answer::Arrange));
            assert!(!puzzle.rearrange(99, 99, 1, &BTreeSet::new()));
        }
    }

    #[test]
    fn deductions_have_one_assignment_and_reject_a_different_suspect() {
        let puzzle = Enigma::new("deduction", &mut WorldDraw::new(492), 2).unwrap();
        let Enigma::Deduction {
            clues,
            culprit,
            places,
            ..
        } = &puzzle
        else {
            unreachable!()
        };
        let mut perms = vec![];
        permute(&mut (0..places.len()).collect::<Vec<_>>(), 0, &mut perms);
        assert!(unique(&perms, clues));
        assert!(puzzle.right(&Answer::Index(*culprit)));
        assert!(!puzzle.right(&Answer::Index((culprit + 1) % places.len())));
    }

    #[test]
    fn linked_rings_and_balance_enforce_legal_moves() {
        let mut rings = Enigma::new("astrolabe", &mut WorldDraw::new(41), 1).unwrap();
        let Enigma::Astrolabe { at, .. } = &rings else {
            unreachable!()
        };
        let before = at.clone();
        assert!(rings.rearrange(1, 0, 1, &BTreeSet::new()));
        let Enigma::Astrolabe { at, .. } = &rings else {
            unreachable!()
        };
        assert_eq!(
            at,
            &[
                before[0],
                (before[1] + 1) % 8,
                (before[2] + 1) % 8,
                before[3]
            ]
        );
        let mut coins = Enigma::new("balance", &mut WorldDraw::new(38), 1).unwrap();
        assert!(!coins.weigh(vec![0, 0], vec![2, 3]));
        assert!(!coins.weigh(vec![0, 1], vec![0, 2]));
        assert!(coins.weigh(vec![0], vec![1]));
        assert!(coins.weigh(vec![2], vec![3]));
        assert!(!coins.weigh(vec![4], vec![5]));
    }
}
