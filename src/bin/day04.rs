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

/// Fast path for barcodes up to 64 characters long (fits in single u64 bitmasks).
fn min_period_u64(line: &[u8]) -> usize {
    let len = line.len();
    let mut masks = [0u64; 6];
    let mut known = 0u64;

    for (i, &b) in line.iter().enumerate() {
        let c = COLOR_LUT[b as usize];
        if c < 6 {
            let bit = 1u64 << i;
            masks[c as usize] |= bit;
            known |= bit;
        }
    }

    let mut active = [0u64; 6];
    let mut active_len = 0usize;
    for m in masks {
        if m != 0 {
            active[active_len] = m;
            active_len += 1;
        }
    }

    if active_len <= 1 {
        return 1;
    }

    let active = &active[..active_len];
    let mut cache = [0u8; 64];

    for p in 1..len {
        let mut ok = true;
        let mut d = p;
        while d < len {
            let state = cache[d];
            if state == 2 {
                ok = false;
                break;
            }
            if state == 0 {
                let both = known & (known >> d);
                let conflict = if both == 0 {
                    false
                } else {
                    let mut same = 0u64;
                    for &m in active {
                        same |= m & (m >> d);
                    }
                    both != same
                };
                if conflict {
                    cache[d] = 2;
                    ok = false;
                    break;
                } else {
                    cache[d] = 1;
                }
            }
            d += p;
        }
        if ok {
            return p;
        }
    }

    len
}

/// General multi-word bitset path for barcodes longer than 64 characters.
fn min_period_multi(line: &[u8]) -> usize {
    let len = line.len();
    let words = len.div_ceil(64);
    let stride = words + 1; // Trailing zero word avoids bounds checks on cross-word shifts.

    let mut color_bits = vec![0u64; 6 * stride];
    let mut known = vec![0u64; stride];
    let mut present = [false; 6];

    for (i, &b) in line.iter().enumerate() {
        let c = COLOR_LUT[b as usize];
        if c < 6 {
            let w = i >> 6;
            let bit = 1u64 << (i & 63);
            color_bits[c as usize * stride + w] |= bit;
            known[w] |= bit;
            present[c as usize] = true;
        }
    }

    let mut active_offsets = [0usize; 6];
    let mut active_len = 0usize;
    for (c, &is_present) in present.iter().enumerate() {
        if is_present {
            active_offsets[active_len] = c * stride;
            active_len += 1;
        }
    }

    if active_len <= 1 {
        return 1;
    }

    let active_offsets = &active_offsets[..active_len];
    let mut cache = vec![0u8; len];

    for p in 1..len {
        let mut ok = true;
        let mut d = p;
        while d < len {
            let state = cache[d];
            if state == 2 {
                ok = false;
                break;
            }
            if state == 0 {
                let ws = d >> 6;
                let bs = d & 63;
                let check_words = (len - d).div_ceil(64);
                let mut conflict = false;

                if bs == 0 {
                    for w in 0..check_words {
                        let both = known[w] & known[w + ws];
                        if both == 0 {
                            continue;
                        }
                        let mut same = 0u64;
                        for &off in active_offsets {
                            same |= color_bits[off + w] & color_bits[off + w + ws];
                        }
                        if both != same {
                            conflict = true;
                            break;
                        }
                    }
                } else {
                    let inv_bs = 64 - bs;
                    for w in 0..check_words {
                        let k_shift = (known[w + ws] >> bs) | (known[w + ws + 1] << inv_bs);
                        let both = known[w] & k_shift;
                        if both == 0 {
                            continue;
                        }
                        let mut same = 0u64;
                        for &off in active_offsets {
                            let c_shift = (color_bits[off + w + ws] >> bs)
                                | (color_bits[off + w + ws + 1] << inv_bs);
                            same |= color_bits[off + w] & c_shift;
                        }
                        if both != same {
                            conflict = true;
                            break;
                        }
                    }
                }

                if conflict {
                    cache[d] = 2;
                    ok = false;
                    break;
                } else {
                    cache[d] = 1;
                }
            }
            d += p;
        }
        if ok {
            return p;
        }
    }

    len
}

pub fn min_period(line: &[u8]) -> usize {
    if line.len() <= 1 {
        return line.len();
    }
    if line.len() <= 64 {
        min_period_u64(line)
    } else {
        min_period_multi(line)
    }
}

pub fn solve(input: &str) -> (u64, u64) {
    let mut part1 = 0u64;
    let mut joined = Vec::with_capacity(input.len());

    for line in input.as_bytes().split(|&b| b == b'\n') {
        let line = line.strip_suffix(b"\r").unwrap_or(line);
        if !line.is_empty() {
            part1 += min_period(line) as u64;
            joined.extend_from_slice(line);
        }
    }

    let part2 = min_period(&joined) as u64;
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

    fn naive_min_period(line: &[u8]) -> usize {
        let n = line.len();
        for p in 1..=n {
            let mut ok = true;
            for r in 0..p {
                let mut expected = 0u8;
                let mut i = r;
                while i < n {
                    let b = line[i];
                    if b != b'?' {
                        if expected == 0 {
                            expected = b;
                        } else if expected != b {
                            ok = false;
                            break;
                        }
                    }
                    i += p;
                }
                if !ok {
                    break;
                }
            }
            if ok {
                return p;
            }
        }
        n
    }

    #[test]
    fn test_part1_examples() {
        assert_eq!(min_period(b"rgbrgbrgbr"), 3);
        assert_eq!(min_period(b"?rv"), 2);
        assert_eq!(min_period(b"o??v???y"), 5);
        assert_eq!(min_period(b"??bg?v??"), 4);
        assert_eq!(min_period(b"??b?????"), 1);
        assert_eq!(min_period(b"???"), 1);

        let full = "rgbrgbrgbr\n?rv\no??v???y\n??bg?v??\n??b?????\n???\n";
        assert_eq!(part1(full), 16);
    }

    #[test]
    fn test_part2_example() {
        let doc = "rro??\n?g\n?g???\n??r?????\n??g?\n??\nyy?v?o\n???v\nb?g??\n?y??v?or\n????r?o\n??\n?????\n?r??v?r\n";
        assert_eq!(part2(doc), 16);
    }

    #[test]
    fn test_wildcard_transitivity_and_long_multiword() {
        assert_eq!(min_period(b"r?g"), 3);
        assert_eq!(min_period(b"r??g"), 2);
        assert_eq!(min_period(b"r???g"), 3);

        let alphabet = *b"roygbv????????";
        let mut state = 0xdead_beef_cafe_babeu64;
        for len in [1, 2, 15, 63, 64, 65, 128, 150] {
            for _ in 0..20 {
                let mut s = Vec::with_capacity(len);
                for _ in 0..len {
                    state ^= state << 13;
                    state ^= state >> 7;
                    state ^= state << 17;
                    s.push(alphabet[(state as usize) % alphabet.len()]);
                }
                let expected = naive_min_period(&s);
                assert_eq!(min_period(&s), expected);
                assert_eq!(min_period_multi(&s), expected);
            }
        }
    }
}
