use std::env;
use std::fs;
use std::io::{self, Read};
use std::time::Instant;

struct Grid {
    height: usize,
    width: usize,
    tree_count: usize,
    cells: Vec<u8>,
    row_words: usize,
    row_stride: usize,
    row_bits: Vec<u64>,
    col_stride: usize,
    col_bits: Vec<u64>,
    trees: Vec<(u16, u16)>,
}

impl Grid {
    fn parse(input: &str) -> Self {
        let mut lines: Vec<&[u8]> = Vec::new();
        for line in input.as_bytes().split(|&b| b == b'\n') {
            let line = line.strip_suffix(b"\r").unwrap_or(line);
            if !line.is_empty() {
                lines.push(line);
            }
        }

        let height = lines.len();
        let width = lines.first().map_or(0, |l| l.len());
        let row_words = width.div_ceil(64);
        let row_stride = row_words + 1;
        let col_stride = height.div_ceil(64) + 1;

        let mut cells = vec![0u8; height * width];
        let mut row_bits = vec![0u64; height * row_stride];
        let mut col_bits = vec![0u64; width * col_stride];
        let mut trees = Vec::new();

        for (r, line) in lines.iter().enumerate() {
            debug_assert_eq!(line.len(), width, "Expected rectangular grid");
            let cell_base = r * width;
            let row_base = r * row_stride;
            let r_word = r >> 6;
            let r_mask = 1u64 << (r & 63);
            for (c, &ch) in line.iter().enumerate() {
                if ch == b'#' {
                    cells[cell_base + c] = 1;
                    row_bits[row_base + (c >> 6)] |= 1u64 << (c & 63);
                    col_bits[c * col_stride + r_word] |= r_mask;
                    trees.push((r as u16, c as u16));
                }
            }
        }

        let tree_count = trees.len();
        Self {
            height,
            width,
            tree_count,
            cells,
            row_words,
            row_stride,
            row_bits,
            col_stride,
            col_bits,
            trees,
        }
    }

    #[inline(always)]
    fn shifted_word(slice: &[u64], word_idx: usize, ws: usize, bs: usize) -> u64 {
        let idx = word_idx + ws;
        if bs == 0 {
            slice[idx]
        } else {
            (slice[idx] >> bs) | (slice[idx + 1] << (64 - bs))
        }
    }

    /// Ultra-fast bit-intersecting sparse solver.
    /// For each top-most tree A = (r1, c1) and row offset dr = r2 - r1 in 0..=min(H-1-r1, c1):
    /// simultaneously finds all side components dc >= 1 where BOTH B = (r2, c1 + dc) AND
    /// D = (r1 + dc, c1 - dr) are trees via (row[r2] >> c1) & (col[c1 - dr] >> r1),
    /// then checks corner C = (r2 + dc, c1 - dr + dc) only for surviving bits.
    fn solve_sparse_bit_intersect(&self) -> (u64, u64) {
        let h = self.height;
        let w = self.width;
        if h < 2 || w < 2 {
            return (0, 0);
        }

        let cells = &self.cells;
        let row_bits = &self.row_bits;
        let col_bits = &self.col_bits;
        let row_stride = self.row_stride;
        let col_stride = self.col_stride;

        let mut part1 = 0u64;
        let mut rotated = 0u64;

        for &(r1_u16, c1_u16) in &self.trees {
            let r1 = r1_u16 as usize;
            let c1 = c1_u16 as usize;
            if r1 + 1 >= h || c1 + 1 >= w {
                continue;
            }

            let c_ws = c1 >> 6;
            let c_bs = c1 & 63;
            let r_ws = r1 >> 6;
            let r_bs = r1 & 63;
            let max_dc_w = w - 1 - c1;
            let max_dr = (h - 1 - r1).min(c1);

            for dr in 0..=max_dr {
                let r2 = r1 + dr;
                let max_dc = max_dc_w.min(h - 1 - r2);
                if max_dc == 0 {
                    break;
                }

                let c_d = c1 - dr;
                let row_slice = &row_bits[r2 * row_stride..];
                let col_slice = &col_bits[c_d * col_stride..];
                let num_words = (max_dc + 1).div_ceil(64);

                let mut hits = 0u64;
                for wi in 0..num_words {
                    let rw = Self::shifted_word(row_slice, wi, c_ws, c_bs);
                    let cw = Self::shifted_word(col_slice, wi, r_ws, r_bs);
                    let mut mask = rw & cw;
                    if wi == 0 {
                        mask &= !1u64; // Require dc >= 1.
                    }
                    let base_dc = wi << 6;
                    while mask != 0 {
                        let bit = mask.trailing_zeros() as usize;
                        mask &= mask - 1;
                        let dc = base_dc + bit;
                        if dc <= max_dc {
                            hits += cells[(r2 + dc) * w + (c_d + dc)] as u64;
                        }
                    }
                }

                if dr == 0 {
                    part1 += hits;
                } else {
                    rotated += hits;
                }
            }
        }

        (part1, part1 + rotated)
    }

    /// Fast O(H * min(H, W)^2 * ceil(W / 64)) bit-parallel bitboard solver for dense grids.
    fn solve_bitboard(&self) -> (u64, u64) {
        let h = self.height;
        let w = self.width;
        let max_s = h.min(w);
        if max_s < 2 {
            return (0, 0);
        }

        let words = self.row_words;
        let plane_stride = h * words;
        let mut shifted = vec![0u64; max_s * plane_stride];

        // Plane 0: unshifted bitset rows.
        for r in 0..h {
            shifted[r * words..(r + 1) * words]
                .copy_from_slice(&self.row_bits[r * self.row_stride..r * self.row_stride + words]);
        }

        // Precompute right-shifted planes for shifts 1..max_s.
        for shift in 1..max_s {
            let ws = shift >> 6;
            let bs = shift & 63;
            let inv_bs = 64 - bs;
            let valid_words = (w - shift).div_ceil(64);
            let dst_base = shift * plane_stride;

            for r in 0..h {
                let src_row_off = r * words;
                let dst_row_off = dst_base + r * words;
                if bs == 0 {
                    for wi in 0..valid_words {
                        shifted[dst_row_off + wi] = shifted[src_row_off + wi + ws];
                    }
                } else {
                    for wi in 0..valid_words {
                        let lo = shifted[src_row_off + wi + ws];
                        let hi = if wi + ws + 1 < words {
                            shifted[src_row_off + wi + ws + 1]
                        } else {
                            0
                        };
                        shifted[dst_row_off + wi] = (lo >> bs) | (hi << inv_bs);
                    }
                }
            }
        }

        let mut part1 = 0u64;
        let mut rotated = 0u64;

        if words == 1 {
            for s in 1..max_s {
                let p_s = s * plane_stride;
                let rows = h - s;

                for r in 0..rows {
                    let mask = shifted[r] & shifted[p_s + r] & shifted[r + s] & shifted[p_s + r + s];
                    part1 += mask.count_ones() as u64;
                }

                for dr in 1..s {
                    let dc = s - dr;
                    let p_dr = dr * plane_stride;
                    let p_dc = dc * plane_stride;
                    for r in 0..rows {
                        let mask = shifted[p_dr + r]
                            & shifted[p_s + r + dr]
                            & shifted[r + dc]
                            & shifted[p_dc + r + s];
                        rotated += mask.count_ones() as u64;
                    }
                }
            }
            return (part1, part1 + rotated);
        }

        for s in 1..max_s {
            let p_s = s * plane_stride;
            let rows = h - s;
            let valid_words = (w - s).div_ceil(64);

            for r in 0..rows {
                let a = r * words;
                let b = p_s + a;
                let c = (r + s) * words;
                let d = p_s + c;
                for wi in 0..valid_words {
                    let mask = shifted[a + wi]
                        & shifted[b + wi]
                        & shifted[c + wi]
                        & shifted[d + wi];
                    part1 += mask.count_ones() as u64;
                }
            }

            for dr in 1..s {
                let dc = s - dr;
                let p_dr = dr * plane_stride;
                let p_dc = dc * plane_stride;
                for r in 0..rows {
                    let a = p_dr + r * words;
                    let b = p_s + (r + dr) * words;
                    let c = (r + dc) * words;
                    let d = p_dc + (r + s) * words;
                    for wi in 0..valid_words {
                        let mask = shifted[a + wi]
                            & shifted[b + wi]
                            & shifted[c + wi]
                            & shifted[d + wi];
                        rotated += mask.count_ones() as u64;
                    }
                }
            }
        }

        (part1, part1 + rotated)
    }

    fn solve(&self) -> (u64, u64) {
        let area = self.height * self.width;
        if self.tree_count * 4 < area {
            self.solve_sparse_bit_intersect()
        } else {
            self.solve_bitboard()
        }
    }
}

pub fn solve(input: &str) -> (u64, u64) {
    Grid::parse(input).solve()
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
        let ones = [
            "#...#\n.....\n.....\n.....\n#...#",
            ".#..#\n.....\n.....\n.#..#\n.....",
            ".....\n.....\n.##..\n.##..\n.....",
            "#.###\n.##.#\n##.##\n.#.#.\n.##.#",
        ];
        for m in ones {
            assert_eq!(part1(m), 1);
        }

        let twos = [
            "#..#\n.##.\n.##.\n#..#",
            "#...#\n.....\n..#.#\n.....\n#.#.#",
            "#...#..\n.......\n..#...#\n.......\n#...#..\n.......\n..#...#",
            ".##..\n.##.#\n.....\n#.##.\n..##.",
        ];
        for m in twos {
            assert_eq!(part1(m), 2);
        }

        assert_eq!(part1("#.#.#\n.....\n#.#.#\n.....\n#.#.#"), 5);
        assert_eq!(part1("#####\n#####\n#####\n#####\n#####"), 30);
    }

    #[test]
    fn test_part2_examples() {
        let ones = [
            "#...#\n.....\n.....\n.....\n#...#",
            ".#...\n....#\n.....\n#....\n...#.",
            "..#..\n.....\n#...#\n.....\n..#..",
            "....#..\n.......\n#......\n.......\n......#\n.......\n..#....",
        ];
        for m in ones {
            let g = Grid::parse(m);
            assert_eq!(g.solve_sparse_bit_intersect().1, 1);
            assert_eq!(g.solve_bitboard().1, 1);
        }

        let sixes = [
            "#..#..#\n.......\n.......\n#..#..#\n.......\n.......\n#..#..#",
            "..#....\n....#..\n.#....#\n...#...\n#....#.\n..#....\n....#..",
        ];
        for m in sixes {
            let g = Grid::parse(m);
            assert_eq!(g.solve_sparse_bit_intersect().1, 6);
            assert_eq!(g.solve_bitboard().1, 6);
        }

        let five = Grid::parse("#.###\n.##.#\n##.##\n.#.#.\n.##.#");
        assert_eq!(five.solve_sparse_bit_intersect(), (1, 5));
        assert_eq!(five.solve_bitboard(), (1, 5));

        let full7 = Grid::parse("#######\n#######\n#######\n#######\n#######\n#######\n#######");
        assert_eq!(full7.solve_sparse_bit_intersect(), (91, 196));
        assert_eq!(full7.solve_bitboard(), (91, 196));
    }

    #[test]
    fn test_sparse_and_bitboard_agree_on_large_multiword_grid() {
        let mut state = 0x1234_5678_9abc_def0u64;
        let mut s = String::new();
        for _ in 0..90 {
            for _ in 0..90 {
                state ^= state << 13;
                state ^= state >> 7;
                state ^= state << 17;
                s.push(if state % 5 == 0 { '#' } else { '.' });
            }
            s.push('\n');
        }
        let g = Grid::parse(&s);
        assert_eq!(g.solve_sparse_bit_intersect(), g.solve_bitboard());
    }
}
