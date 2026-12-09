use std::env;
use std::fs;
use std::io::{self, Read};
use std::time::Instant;

// Direction bit positions: U=0, R=1, D=2, L=3
const U_BIT: u8 = 1 << 0;
const R_BIT: u8 = 1 << 1;
const D_BIT: u8 = 1 << 2;
const L_BIT: u8 = 1 << 3;

const SHAPE_COST: [u64; 16] = {
    let mut t = [0u64; 16];
    t[(U_BIT | D_BIT) as usize] = 2; // |
    t[(L_BIT | R_BIT) as usize] = 3; // -
    t[(D_BIT | R_BIT) as usize] = 5; // F
    t[(D_BIT | L_BIT) as usize] = 7; // 7
    t[(U_BIT | R_BIT) as usize] = 11; // L
    t[(U_BIT | L_BIT) as usize] = 13; // J
    t
};

#[inline]
fn char_to_mask(ch: u8) -> Option<u8> {
    match ch {
        b'|' => Some(U_BIT | D_BIT),
        b'-' => Some(L_BIT | R_BIT),
        b'F' => Some(D_BIT | R_BIT),
        b'7' => Some(D_BIT | L_BIT),
        b'L' => Some(U_BIT | R_BIT),
        b'J' => Some(U_BIT | L_BIT),
        _ => None,
    }
}

struct Board {
    h: usize,
    w: usize,
    stride: usize,
    total_traces: u32,
    is_obs: Vec<bool>,
    known: Vec<u8>,
    conn: Vec<u8>,
    queued: Vec<bool>,
    queue: Vec<usize>,
    // O(1) open-chain endpoint tracking (no Union-Find needed in a degree <= 2 graph)
    other_end: Vec<usize>,
    chain_len: Vec<u32>,
    closed_loops: u32,
    forbid_subloops: bool,
}

impl Board {
    fn parse(input: &str) -> Self {
        let lines: Vec<&[u8]> = input
            .as_bytes()
            .split(|&b| b == b'\n')
            .map(|l| l.strip_suffix(b"\r").unwrap_or(l))
            .filter(|l| !l.is_empty())
            .collect();

        let h = lines.len();
        let w = lines[0].len();
        // 1-cell obstruction border around the grid eliminates all bounds checks & div/mod.
        let stride = w + 2;
        let total_cells = (h + 2) * stride;

        let mut is_obs = vec![true; total_cells];
        let mut total_traces = 0u32;

        for (r, line) in lines.iter().enumerate() {
            let base = (r + 1) * stride + 1;
            for (c, &ch) in line.iter().enumerate() {
                if ch != b'#' {
                    is_obs[base + c] = false;
                    total_traces += 1;
                }
            }
        }

        let mut board = Self {
            h,
            w,
            stride,
            total_traces,
            is_obs,
            known: vec![0u8; total_cells],
            conn: vec![0u8; total_cells],
            queued: vec![false; total_cells],
            queue: Vec::with_capacity(total_traces as usize),
            other_end: (0..total_cells).collect(),
            chain_len: vec![1u32; total_cells],
            closed_loops: 0,
            forbid_subloops: false,
        };

        // Mark all edges touching border/obstruction cells as 0, and apply undamaged traces.
        for r in 0..h {
            let line = lines[r];
            let base = (r + 1) * stride + 1;
            for c in 0..w {
                let idx = base + c;
                let ch = line[c];
                if ch == b'#' {
                    continue;
                }
                if board.is_obs[idx - stride] {
                    board.set_edge(idx, U_BIT, false);
                }
                if board.is_obs[idx + stride] {
                    board.set_edge(idx, D_BIT, false);
                }
                if board.is_obs[idx - 1] {
                    board.set_edge(idx, L_BIT, false);
                }
                if board.is_obs[idx + 1] {
                    board.set_edge(idx, R_BIT, false);
                }
                if let Some(mask) = char_to_mask(ch) {
                    board.set_edge(idx, U_BIT, mask & U_BIT != 0);
                    board.set_edge(idx, R_BIT, mask & R_BIT != 0);
                    board.set_edge(idx, D_BIT, mask & D_BIT != 0);
                    board.set_edge(idx, L_BIT, mask & L_BIT != 0);
                }
            }
        }

        board
    }

    #[inline(always)]
    fn maybe_queue(&mut self, idx: usize) {
        if !self.is_obs[idx] && !self.queued[idx] {
            let k = self.known[idx];
            if k != 0xF {
                let ones = self.conn[idx].count_ones();
                let zeros = (k & !self.conn[idx]).count_ones();
                if ones == 2 || zeros == 2 {
                    self.queued[idx] = true;
                    self.queue.push(idx);
                }
            }
        }
    }

    #[inline(always)]
    fn forbid_if_adjacent_endpoints(&mut self, eu: usize, ev: usize, len: u32) {
        if len >= self.total_traces || eu == ev {
            return;
        }
        let s = self.stride;
        if eu + 1 == ev {
            self.set_edge(eu, R_BIT, false);
        } else if ev + 1 == eu {
            self.set_edge(eu, L_BIT, false);
        } else if eu + s == ev {
            self.set_edge(eu, D_BIT, false);
        } else if ev + s == eu {
            self.set_edge(eu, U_BIT, false);
        }
    }

    fn set_edge(&mut self, u: usize, dir_bit: u8, val: bool) {
        if self.known[u] & dir_bit != 0 {
            debug_assert_eq!(self.conn[u] & dir_bit != 0, val);
            return;
        }

        let s = self.stride;
        let (v, opp_bit) = match dir_bit {
            U_BIT => (u - s, D_BIT),
            R_BIT => (u + 1, L_BIT),
            D_BIT => (u + s, U_BIT),
            _ => (u - 1, R_BIT),
        };

        self.known[u] |= dir_bit;
        self.known[v] |= opp_bit;
        if val {
            self.conn[u] |= dir_bit;
            self.conn[v] |= opp_bit;

            let eu = self.other_end[u];
            let ev = self.other_end[v];
            if eu == v {
                self.closed_loops += 1;
            } else {
                let new_len = self.chain_len[u] + self.chain_len[v];
                self.other_end[eu] = ev;
                self.other_end[ev] = eu;
                self.chain_len[eu] = new_len;
                self.chain_len[ev] = new_len;
                if self.forbid_subloops {
                    self.forbid_if_adjacent_endpoints(eu, ev, new_len);
                }
            }
        }

        self.maybe_queue(u);
        self.maybe_queue(v);
    }

    fn propagate(&mut self) {
        let mut head = 0usize;
        while head < self.queue.len() {
            let u = self.queue[head];
            head += 1;
            self.queued[u] = false;

            let k = self.known[u];
            if k == 0xF {
                continue;
            }
            let ones = self.conn[u].count_ones();
            let fill_val = ones != 2;

            let mut rem = (!k) & 0xF;
            while rem != 0 {
                let bit = 1u8 << rem.trailing_zeros();
                rem &= rem - 1;
                self.set_edge(u, bit, fill_val);
            }
        }
        self.queue.clear();
    }

    fn score(&self) -> u64 {
        let mut total = 0u64;
        for r in 0..self.h {
            let base = (r + 1) * self.stride + 1;
            let r_term = 1 + r as u64;
            for c in 0..self.w {
                let idx = base + c;
                if !self.is_obs[idx] && self.known[idx] == 0xF {
                    let factor = r_term + 1000 * (c as u64);
                    total += SHAPE_COST[self.conn[idx] as usize] * factor;
                }
            }
        }
        total
    }
}

pub fn solve(input: &str) -> (u64, u64) {
    let mut board = Board::parse(input);

    // Phase 1 (Part 1): pure local degree-2 propagation.
    board.propagate();
    let ans1 = board.score();

    // Phase 2 (Part 2): enable no-premature-subloop rule & seed from existing open chains.
    board.forbid_subloops = true;
    for r in 0..board.h {
        let base = (r + 1) * board.stride + 1;
        for c in 0..board.w {
            let u = base + c;
            if !board.is_obs[u] && board.known[u] != 0xF {
                let eu = board.other_end[u];
                let len = board.chain_len[u];
                board.forbid_if_adjacent_endpoints(u, eu, len);
            }
        }
    }
    board.propagate();

    debug_assert_eq!(board.closed_loops, 1, "Expected a single closed circuit");
    let ans2 = board.score();

    (ans1, ans2)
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
    fn test_examples_both_parts() {
        let ex1 = "...#..\n......\nF...F.\nL..7..\n......\n...#..\n";
        assert_eq!(solve(ex1), (290_521, 662_985));

        let ex2 = "F-7\n|#|\nL-J\n";
        assert_eq!(solve(ex2), (50_104, 50_104));

        let ex3 = "\
..........
.|.F..|...
..|....-..
...L.F-..J
L...#...-.
.....-...|
..7#L..|..
|.........
..||..-.-.
..........
";
        assert_eq!(solve(ex3), (1_853_455, 2_663_193));
    }
}
