use std::env;
use std::fs;
use std::io::{self, Read};
use std::time::Instant;

const COLOR_LUT: [u8; 256] = {
    let mut lut = [u8::MAX; 256];
    lut[b'r' as usize] = 0;
    lut[b'o' as usize] = 1;
    lut[b'y' as usize] = 2;
    lut[b'g' as usize] = 3;
    lut[b'b' as usize] = 4;
    lut[b'v' as usize] = 5;
    lut
};

pub fn solve(input: &str) -> (u64, u64) {
    let mut cur: u8 = 0; // Starts at red ('r')
    let mut wraps: u64 = 0;
    let mut count: u64 = 0;
    let mut seen: u8 = 0;

    for &b in input.as_bytes() {
        let next = COLOR_LUT[b as usize];
        if next < 6 {
            wraps += (next <= cur) as u64;
            cur = next;
            count += 1;
            seen |= 1 << next;
        }
    }

    let part1 = (cur as u64) + wraps * 6;
    let part2 = if count == 0 {
        0
    } else {
        let nonzero = seen >> 1;
        if nonzero == 0 {
            count * 6
        } else {
            let min_nonzero = (nonzero.trailing_zeros() as u64) + 1;
            (count - 1) * 6 + min_nonzero
        }
    };

    (part1, part2)
}

pub fn part1(input: &str) -> u64 {
    solve(input).0
}

pub fn part2(input: &str) -> u64 {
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
    fn test_part1_examples() {
        assert_eq!(part1("obbvb"), 16);
        assert_eq!(part1("roygbv"), 11);
        assert_eq!(part1("vbgyor"), 30);
        assert_eq!(part1("vvvvvv"), 35);
    }

    #[test]
    fn test_part2_examples() {
        assert_eq!(part2("rybryb"), 32);
        assert_eq!(part2("vrvbvg"), 33);
        assert_eq!(part2("groovyyoyo"), 55);
        assert_eq!(part2("roygbvroygbvroygbv"), 103);
    }

    #[test]
    fn test_edge_cases() {
        assert_eq!(solve(""), (0, 0));
        assert_eq!(solve("o"), (1, 1));
        assert_eq!(solve("r"), (6, 6));
        assert_eq!(solve("rrr"), (18, 18));
        assert_eq!(solve("v"), (5, 5));
        assert_eq!(solve("vb"), (10, 10));
        assert_eq!(solve("  obbvb\r\n"), (16, 25));
    }
}
