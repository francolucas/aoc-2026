use std::collections::HashMap;
use std::env;
use std::fs;
use std::hash::{BuildHasherDefault, Hasher};
use std::io::{self, Read};
use std::time::Instant;

const DIRECT_LIMIT: usize = 4096;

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

type FastMap<K, V> = HashMap<K, V, BuildHasherDefault<FxHasher>>;

#[inline]
fn update_top3(top: &mut [(u32, u64); 3], count: u32, id: u64) {
    if count > top[2].0 {
        if count > top[0].0 {
            top[2] = top[1];
            top[1] = top[0];
            top[0] = (count, id);
        } else if count > top[1].0 {
            top[2] = top[1];
            top[1] = (count, id);
        } else {
            top[2] = (count, id);
        }
    }
}

#[inline]
fn update_bottom3(bottom: &mut [(u32, u64); 3], count: u32, id: u64) {
    if count < bottom[2].0 {
        if count < bottom[0].0 {
            bottom[2] = bottom[1];
            bottom[1] = bottom[0];
            bottom[0] = (count, id);
        } else if count < bottom[1].0 {
            bottom[2] = bottom[1];
            bottom[1] = (count, id);
        } else {
            bottom[2] = (count, id);
        }
    }
}

pub fn solve(input: &str) -> (u128, u128) {
    let bytes = input.as_bytes();
    let mut direct = [0u32; DIRECT_LIMIT];
    let mut min_direct = DIRECT_LIMIT;
    let mut max_direct = 0usize;
    let mut overflow: FastMap<u64, u32> = FastMap::default();

    let mut i = 0;
    let len = bytes.len();
    while i < len {
        let b = bytes[i];
        if b.is_ascii_digit() {
            let mut val = (b - b'0') as u64;
            i += 1;
            while i < len {
                let d = bytes[i].wrapping_sub(b'0');
                if d < 10 {
                    val = val * 10 + d as u64;
                    i += 1;
                } else {
                    break;
                }
            }

            if val < DIRECT_LIMIT as u64 {
                let idx = val as usize;
                direct[idx] += 1;
                if idx < min_direct {
                    min_direct = idx;
                }
                if idx > max_direct {
                    max_direct = idx;
                }
            } else {
                *overflow.entry(val).or_insert(0) += 1;
            }
        } else {
            i += 1;
        }
    }

    let mut top = [(0u32, 0u64); 3];
    let mut bottom = [(u32::MAX, 0u64); 3];

    if min_direct < DIRECT_LIMIT {
        for idx in min_direct..=max_direct {
            let count = direct[idx];
            if count > 0 {
                let id = idx as u64;
                update_top3(&mut top, count, id);
                update_bottom3(&mut bottom, count, id);
            }
        }
    }

    for (id, count) in overflow {
        update_top3(&mut top, count, id);
        update_bottom3(&mut bottom, count, id);
    }

    debug_assert!(top[2].0 > 0, "Expected at least 3 distinct IDs");
    debug_assert!(bottom[2].0 < u32::MAX, "Expected at least 3 distinct IDs");

    let part1 = (top[0].1 as u128) * (top[1].1 as u128) * (top[2].1 as u128);
    let part2 = (bottom[0].1 as u128) * (bottom[1].1 as u128) * (bottom[2].1 as u128);
    (part1, part2)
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

    const EXAMPLE: &str = "57 57 55 57 76 78 57 45 43 78 43 76 43 78 57 45 57 76 43 43 76";

    #[test]
    fn test_example_both_parts() {
        assert_eq!(solve(EXAMPLE), (186_276, 193_050));
    }

    #[test]
    fn test_multiline_whitespace() {
        let input = "\n  57\t57\r\n55 57  76 78 57 45 43 78\n43 76 43 78 57 45 57 76 43 43 76  \n";
        assert_eq!(solve(input), (186_276, 193_050));
    }

    #[test]
    fn test_large_ids_overflow_map() {
        let input = "100000 100000 100000 100000 200000 200000 200000 300000 300000 400000";
        assert_eq!(
            solve(input),
            (
                100_000u128 * 200_000 * 300_000,
                400_000u128 * 300_000 * 200_000
            )
        );
    }

    #[test]
    fn test_mixed_direct_and_large_ids() {
        let input = "5 5 5 5 10000 10000 10000 20 20 99999";
        assert_eq!(
            solve(input),
            (5u128 * 10_000 * 20, 99_999u128 * 20 * 10_000)
        );
    }
}
