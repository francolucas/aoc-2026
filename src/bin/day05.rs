use std::collections::HashSet;
use std::env;
use std::fs;
use std::hash::{BuildHasherDefault, Hasher};
use std::io::{self, Read};
use std::time::Instant;

const MAX_DISPLAY: u64 = 9999;
const STATE_COUNT: usize = 10_000;

#[derive(Default)]
struct FxHasher {
    hash: u64,
}

impl Hasher for FxHasher {
    #[inline]
    fn finish(&self) -> u64 {
        self.hash
    }

    #[inline]
    fn write(&mut self, bytes: &[u8]) {
        for &b in bytes {
            self.hash = (self.hash.rotate_left(5) ^ (b as u64)).wrapping_mul(0x517cc1b727220a95);
        }
    }

    #[inline]
    fn write_u64(&mut self, i: u64) {
        self.hash = (self.hash.rotate_left(5) ^ i).wrapping_mul(0x517cc1b727220a95);
    }
}

type FastSet<K> = HashSet<K, BuildHasherDefault<FxHasher>>;

#[derive(Debug, Clone)]
enum Button {
    Append { val: u64, mul: u64 },
    Mul(u64),
    Div(u64),
    ReplaceDigit(u64, u64),
    ReplaceStr(String, String),
    Oct,
    Bksp,
}

impl Button {
    fn parse(token: &str) -> Self {
        let inner = token
            .strip_prefix('[')
            .and_then(|s| s.strip_suffix(']'))
            .unwrap_or_else(|| panic!("Invalid button token: {token}"));

        if inner == "oct" {
            Self::Oct
        } else if inner == "bksp" {
            Self::Bksp
        } else if let Some(rest) = inner.strip_prefix('*') {
            Self::Mul(rest.parse().expect("Invalid multiplier"))
        } else if let Some(rest) = inner.strip_prefix('/') {
            Self::Div(rest.parse().expect("Invalid divisor"))
        } else if let Some((a, b)) = inner.split_once("->") {
            if a.len() == 1 && b.len() == 1 {
                let da = a.parse::<u64>().expect("Invalid replace digit");
                let db = b.parse::<u64>().expect("Invalid replace digit");
                Self::ReplaceDigit(da, db)
            } else {
                Self::ReplaceStr(a.to_string(), b.to_string())
            }
        } else {
            let val: u64 = inner.parse().expect("Invalid append value");
            let mul = 10u64.pow(inner.len() as u32);
            Self::Append { val, mul }
        }
    }

    #[inline]
    fn apply(&self, x: u64) -> u64 {
        match self {
            Button::Append { val, mul } => {
                if x == 0 {
                    *val
                } else {
                    x * (*mul) + (*val)
                }
            }
            Button::Mul(a) => x * (*a),
            Button::Div(a) => x / (*a),
            Button::ReplaceDigit(a, b) => {
                if x == 0 {
                    return if *a == 0 { *b } else { 0 };
                }
                let mut n = x;
                let mut out = 0u64;
                let mut place = 1u64;
                while n > 0 {
                    let d = n % 10;
                    let nd = if d == *a { *b } else { d };
                    out += nd * place;
                    place *= 10;
                    n /= 10;
                }
                out
            }
            Button::ReplaceStr(a, b) => {
                let replaced = x.to_string().replace(a.as_str(), b.as_str());
                if replaced.is_empty() {
                    0
                } else {
                    replaced.parse().expect("Overflow after string replace")
                }
            }
            Button::Oct => {
                let mut n = x;
                let mut out = 0u64;
                let mut place = 1u64;
                while n > 0 {
                    out += (n & 7) * place;
                    place *= 10;
                    n >>= 3;
                }
                out
            }
            Button::Bksp => x / 10,
        }
    }

    /// Applies the button under the 4-digit screen limit (returns None if it would exceed 9999).
    #[inline]
    fn apply_capped(&self, x: u64) -> Option<u64> {
        match self {
            Button::Append { val, mul } => {
                let next = if x == 0 { *val } else { x * (*mul) + (*val) };
                (next <= MAX_DISPLAY).then_some(next)
            }
            Button::Mul(a) => {
                let next = x * (*a);
                (next <= MAX_DISPLAY).then_some(next)
            }
            Button::Div(a) => Some(x / (*a)),
            Button::ReplaceDigit(_, _) => Some(self.apply(x)),
            Button::ReplaceStr(_, _) => {
                let next = self.apply(x);
                (next <= MAX_DISPLAY).then_some(next)
            }
            Button::Oct => {
                // 0o7777 = 4095 is the largest value whose octal representation fits in 4 digits.
                if x >= 4096 {
                    return None;
                }
                let mut n = x;
                let mut out = 0u64;
                let mut place = 1u64;
                while n > 0 {
                    out += (n & 7) * place;
                    place *= 10;
                    n >>= 3;
                }
                Some(out)
            }
            Button::Bksp => Some(x / 10),
        }
    }
}

fn parse_buttons(input: &str) -> Vec<Button> {
    input.split_whitespace().map(Button::parse).collect()
}

fn part1_uncapped(buttons: &[Button]) -> u128 {
    let mut visited: FastSet<u64> = FastSet::default();
    visited.insert(0);

    let mut frontier = vec![0u64];
    let mut next_frontier = Vec::new();

    for _ in 0..3 {
        next_frontier.clear();
        for &cur in &frontier {
            for btn in buttons {
                let next = btn.apply(cur);
                if visited.insert(next) {
                    next_frontier.push(next);
                }
            }
        }
        std::mem::swap(&mut frontier, &mut next_frontier);
    }

    visited.iter().map(|&v| v as u128).sum()
}

pub fn solve(input: &str) -> (u128, u128) {
    let buttons = parse_buttons(input);

    // 10,000-state L1-cache bitset + stack-allocated BFS queue (zero heap allocations).
    let mut visited = [0u64; STATE_COUNT.div_ceil(64)];
    let mut queue = [0u16; STATE_COUNT];

    visited[0] = 1; // mark 0 visited
    queue[0] = 0;
    let mut head = 0usize;
    let mut tail = 1usize;

    let mut total_sum = 0u128;
    let mut part1_sum = 0u128;
    let mut depth = 0u32;
    let mut level_end = 1usize;
    let mut part1_overflowed = false;

    while head < tail {
        let cur = queue[head] as u64;
        head += 1;

        for btn in &buttons {
            if let Some(next) = btn.apply_capped(cur) {
                let idx = next as usize;
                let w = idx >> 6;
                let mask = 1u64 << (idx & 63);
                if visited[w] & mask == 0 {
                    visited[w] |= mask;
                    queue[tail] = next as u16;
                    tail += 1;
                    total_sum += next as u128;
                }
            } else if depth < 3 {
                part1_overflowed = true;
            }
        }

        if head == level_end {
            depth += 1;
            if depth == 3 {
                part1_sum = total_sum;
            }
            level_end = tail;
        }
    }

    if depth < 3 {
        part1_sum = total_sum;
    }

    let ans1 = if part1_overflowed {
        part1_uncapped(&buttons)
    } else {
        part1_sum
    };

    (ans1, total_sum)
}

pub fn part1(input: &str) -> u128 {
    solve(input).0
}

pub fn part2(input: &str) -> u128 {
    solve(input).1
}

fn read_input() -> String {
    if let Some(path) = env::args().nth(1) {
        fs::read_to_string(&path).unwrap_or_else(|e| panic!("Failed to read {path}: {e}"))
    } else {
        let mut buf = String::new();
        io::stdin()
            .read_to_string(&mut buf)
            .expect("Failed to read stdin");
        buf
    }
}

fn main() {
    let input = read_input();
    let start = Instant::now();
    let (ans1, ans2) = solve(&input);
    let elapsed = start.elapsed();
    println!("Part 1: {ans1}");
    println!("Part 2: {ans2}");
    println!("Total time: {elapsed:?}");
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_button_ops() {
        assert_eq!(Button::parse("[3]").apply(0), 3);
        assert_eq!(Button::parse("[3]").apply(3), 33);
        assert_eq!(Button::parse("[*11]").apply(0), 0);
        assert_eq!(Button::parse("[*11]").apply(123), 1353);
        assert_eq!(Button::parse("[/7]").apply(118), 16);
        assert_eq!(Button::parse("[/7]").apply(16), 2);
        assert_eq!(Button::parse("[1->8]").apply(101), 808);
        assert_eq!(Button::parse("[0->8]").apply(0), 8);
        assert_eq!(Button::parse("[oct]").apply(123), 173);
        assert_eq!(Button::parse("[oct]").apply(173), 255);
        assert_eq!(Button::parse("[bksp]").apply(26), 2);
        assert_eq!(Button::parse("[bksp]").apply(2), 0);
        assert_eq!(Button::parse("[bksp]").apply(0), 0);
        assert_eq!(Button::parse("[*2]").apply_capped(4096), Some(8192));
        assert_eq!(Button::parse("[*2]").apply_capped(8192), None);
        assert_eq!(Button::parse("[oct]").apply_capped(4095), Some(7777));
        assert_eq!(Button::parse("[oct]").apply_capped(4096), None);
    }

    #[test]
    fn test_example_both_parts() {
        let ex = "[9] [*9] [/2] [1->9] [oct] [bksp]";
        assert_eq!(solve(ex), (4268, 35_332_647));
    }
}
