use std::env;
use std::fs;
use std::io::{self, Read};
use std::time::Instant;

const PART2_OFFSET: u128 = 100_000_000_000_000;

struct Params<'a> {
    seed: &'a [u8],
    start: u128,
    length: usize,
}

fn parse_input(input: &str) -> Params<'_> {
    let mut seed: &[u8] = b"";
    let mut start: u128 = 0;
    let mut length: usize = 0;

    for line in input.lines() {
        let line = line.trim();
        if let Some(rest) = line.strip_prefix("Seed:") {
            seed = rest.trim().as_bytes();
        } else if let Some(rest) = line.strip_prefix("Password start:") {
            start = rest.trim().parse().expect("Invalid Password start");
        } else if let Some(rest) = line.strip_prefix("Password length:") {
            length = rest.trim().parse().expect("Invalid Password length");
        }
    }

    Params {
        seed,
        start,
        length,
    }
}

/// Returns the 1-indexed character at position `pos` in O(log log pos) time and O(1) space.
#[inline]
fn char_at(seed: &[u8], mut pos: u128) -> u8 {
    let base_len = seed.len() as u128;
    while pos > base_len {
        let k = pos - base_len;
        // Find smallest n >= 1 such that n * (n + 1) / 2 >= k.
        let mut n = ((8 * k).isqrt().saturating_sub(1)) / 2;
        while n * (n + 1) / 2 < k {
            n += 1;
        }
        let prev_total = base_len + (n - 1) * n / 2;
        let offset = pos - prev_total; // 1..=n
        pos = 2 * n - offset;
    }
    seed[(pos - 1) as usize]
}

pub fn solve_range(seed: &[u8], start: u128, length: usize) -> String {
    let mut out = Vec::with_capacity(length);
    for i in 0..length {
        out.push(char_at(seed, start + i as u128));
    }
    String::from_utf8(out).unwrap()
}

pub fn solve(input: &str) -> (String, String) {
    let p = parse_input(input);
    let ans1 = solve_range(p.seed, p.start, p.length);
    let ans2 = solve_range(p.seed, p.start + PART2_OFFSET, p.length);
    (ans1, ans2)
}

pub fn part1(input: &str) -> String {
    let p = parse_input(input);
    solve_range(p.seed, p.start, p.length)
}

pub fn part2(input: &str) -> String {
    let p = parse_input(input);
    solve_range(p.seed, p.start + PART2_OFFSET, p.length)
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

    fn brute_string(seed: &str, target_len: usize) -> String {
        let mut s = seed.as_bytes().to_vec();
        let mut n = 1usize;
        while s.len() < target_len {
            let chunk: Vec<u8> = s[n - 1..2 * n - 1].iter().rev().copied().collect();
            s.extend_from_slice(&chunk);
            n += 1;
        }
        String::from_utf8(s).unwrap()
    }

    #[test]
    fn test_examples_both_parts() {
        let ex = "Seed: abcde\nPassword start: 60\nPassword length: 8\n";
        assert_eq!(solve(ex), ("dceacbed".to_string(), "edebcaac".to_string()));
    }

    #[test]
    fn test_matches_bruteforce_prefix() {
        let brute = brute_string("njdpgsrw", 2000);
        for pos in 1..=2000 {
            assert_eq!(char_at(b"njdpgsrw", pos as u128), brute.as_bytes()[pos - 1]);
        }
    }
}
