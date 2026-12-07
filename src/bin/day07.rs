use std::collections::HashMap;
use std::env;
use std::fs;
use std::hash::{BuildHasherDefault, Hasher};
use std::io::{self, Read};
use std::time::Instant;

// Mersenne prime P = 2^61 - 1: fast exact modular arithmetic with zero 128-bit division.
const P: u64 = (1u64 << 61) - 1;

#[inline(always)]
fn add_mod(a: u64, b: u64) -> u64 {
    let s = a + b;
    if s >= P { s - P } else { s }
}

#[inline(always)]
fn sub_mod(a: u64, b: u64) -> u64 {
    if a >= b { a - b } else { a + P - b }
}

#[inline(always)]
fn mul_mod(a: u64, b: u64) -> u64 {
    let prod = (a as u128) * (b as u128);
    let lo = (prod as u64) & P;
    let hi = (prod >> 61) as u64;
    add_mod(lo, hi)
}

fn pow_mod(mut base: u64, mut exp: u64) -> u64 {
    let mut res = 1u64;
    while exp > 0 {
        if exp & 1 != 0 {
            res = mul_mod(res, base);
        }
        base = mul_mod(base, base);
        exp >>= 1;
    }
    res
}

#[inline]
fn inv_mod(a: u64) -> u64 {
    debug_assert!(a != 0);
    pow_mod(a, P - 2)
}

#[inline(always)]
fn to_mod(x: i64) -> u64 {
    x.rem_euclid(P as i64) as u64
}

#[inline(always)]
fn from_mod(v: u64) -> i64 {
    if v > P / 2 {
        -((P - v) as i64)
    } else {
        v as i64
    }
}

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
fn encode_name(bytes: &[u8]) -> u64 {
    let mut key = 0u64;
    for &b in bytes {
        key = key * 27 + ((b - b'A') as u64 + 1);
    }
    key
}

#[inline]
fn parse_i64(bytes: &[u8]) -> i64 {
    let mut idx = 0;
    let neg = if bytes[0] == b'-' {
        idx = 1;
        true
    } else if bytes[0] == b'+' {
        idx = 1;
        false
    } else {
        false
    };
    let mut val = 0i64;
    while idx < bytes.len() {
        val = val * 10 + (bytes[idx] - b'0') as i64;
        idx += 1;
    }
    if neg { -val } else { val }
}

#[inline]
fn parse_pair(token: &[u8]) -> (i64, i64) {
    let comma = token.iter().position(|&b| b == b',').expect("Expected comma");
    (parse_i64(&token[..comma]), parse_i64(&token[comma + 1..]))
}

/// Weighted Union-Find maintaining val[u] = val[parent[u]] + (dx[u], dy[u]).
struct PotentialDsu {
    parent: Vec<u32>,
    dx: Vec<i64>,
    dy: Vec<i64>,
}

impl PotentialDsu {
    fn new(n: usize) -> Self {
        Self {
            parent: (0..n as u32).collect(),
            dx: vec![0; n],
            dy: vec![0; n],
        }
    }

    fn find(&mut self, mut u: u32) -> u32 {
        let mut root = u;
        while self.parent[root as usize] != root {
            root = self.parent[root as usize];
        }
        // Iterative path compression accumulating offsets.
        if self.parent[u as usize] != root {
            let mut stack = Vec::new();
            while u != root {
                stack.push(u);
                u = self.parent[u as usize];
            }
            while let Some(v) = stack.pop() {
                let p = self.parent[v as usize];
                self.dx[v as usize] += self.dx[p as usize];
                self.dy[v as usize] += self.dy[p as usize];
                self.parent[v as usize] = root;
            }
        }
        root
    }

    /// Enforces val[y] - val[x] = (ox, oy). Returns true if two components merged.
    fn union(&mut self, y: u32, x: u32, ox: i64, oy: i64) -> bool {
        let ry = self.find(y);
        let rx = self.find(x);
        let ndx = ox + self.dx[x as usize] - self.dx[y as usize];
        let ndy = oy + self.dy[x as usize] - self.dy[y as usize];
        if ry == rx {
            debug_assert_eq!((ndx, ndy), (0, 0), "Inconsistent offset constraint");
            return false;
        }
        self.parent[ry as usize] = rx;
        self.dx[ry as usize] = ndx;
        self.dy[ry as usize] = ndy;
        true
    }
}

struct SparseRow {
    terms: Vec<(u32, u64)>, // sorted by col
    bx: u64,
    by: u64,
    active: bool,
}

fn solve_for_target(
    dsu: &mut PotentialDsu,
    mids: &[(u32, u32, u32)],
    zero_id: u32,
    target_id: u32,
) -> (i64, i64) {
    let rzero = dsu.find(zero_id);
    let rtarget = dsu.find(target_id);
    if rtarget == rzero {
        return (
            dsu.dx[target_id as usize] - dsu.dx[zero_id as usize],
            dsu.dy[target_id as usize] - dsu.dy[zero_id as usize],
        );
    }

    // Build reduced sparse midpoint equations over non-zero DSU roots.
    let mut root_to_col: FastMap<u32, u32> = FastMap::default();
    let mut get_col = |r: u32| -> u32 {
        let next = root_to_col.len() as u32;
        *root_to_col.entry(r).or_insert(next)
    };
    let target_col = get_col(rtarget);

    let mut rows: Vec<SparseRow> = Vec::new();
    for &(z, a, b) in mids {
        let rz = dsu.find(z);
        let ra = dsu.find(a);
        let rb = dsu.find(b);
        if rz == ra && ra == rb {
            continue;
        }
        let ozx = dsu.dx[z as usize];
        let ozy = dsu.dy[z as usize];
        let oax = dsu.dx[a as usize];
        let oay = dsu.dy[a as usize];
        let obx = dsu.dx[b as usize];
        let oby = dsu.dy[b as usize];

        // 2*rz - ra - rb = oa + ob - 2*oz
        let mut terms: Vec<(u32, i64)> = Vec::with_capacity(3);
        let mut add_term = |r: u32, coeff: i64| {
            if r == rzero {
                return;
            }
            let c = get_col(r);
            if let Some(entry) = terms.iter_mut().find(|(col, _)| *col == c) {
                entry.1 += coeff;
            } else {
                terms.push((c, coeff));
            }
        };
        add_term(rz, 2);
        add_term(ra, -1);
        add_term(rb, -1);
        terms.retain(|&(_, coeff)| coeff != 0);
        if terms.is_empty() {
            continue;
        }
        terms.sort_unstable_by_key(|&(c, _)| c);

        let bx = to_mod(oax + obx - 2 * ozx);
        let by = to_mod(oay + oby - 2 * ozy);
        let mod_terms = terms.into_iter().map(|(c, v)| (c, to_mod(v))).collect();
        rows.push(SparseRow {
            terms: mod_terms,
            bx,
            by,
            active: true,
        });
    }

    let num_cols = root_to_col.len();
    let mut col_rows: Vec<Vec<usize>> = vec![Vec::new(); num_cols];
    for (ri, row) in rows.iter().enumerate() {
        for &(c, _) in &row.terms {
            col_rows[c as usize].push(ri);
        }
    }

    // Check if target is already isolated in a 1-term row.
    let extract_if_solved = |row: &SparseRow| -> Option<(i64, i64)> {
        if row.terms.len() == 1 && row.terms[0].0 == target_col {
            let inv = inv_mod(row.terms[0].1);
            let rx_x = from_mod(mul_mod(row.bx, inv));
            let rx_y = from_mod(mul_mod(row.by, inv));
            return Some((rx_x, rx_y));
        }
        None
    };

    for row in &rows {
        if let Some((rx_x, rx_y)) = extract_if_solved(row) {
            return (
                rx_x + dsu.dx[target_id as usize] - dsu.dx[zero_id as usize],
                rx_y + dsu.dy[target_id as usize] - dsu.dy[zero_id as usize],
            );
        }
    }

    // Dynamic Markowitz sparse elimination mod P:
    // Always pick the non-target column with fewest active rows (degree-1 rows are peeled for free).
    let mut eliminated = vec![false; num_cols];
    let mut scratch: Vec<(u32, u64)> = Vec::new();

    loop {
        let mut best_col: Option<usize> = None;
        let mut best_deg = usize::MAX;

        for c in 0..num_cols {
            if c == target_col as usize || eliminated[c] {
                continue;
            }
            col_rows[c].retain(|&ri| {
                rows[ri].active
                    && rows[ri]
                        .terms
                        .binary_search_by_key(&(c as u32), |&(col, _)| col)
                        .is_ok()
            });
            col_rows[c].sort_unstable();
            col_rows[c].dedup();
            let deg = col_rows[c].len();
            if deg == 0 {
                eliminated[c] = true;
                continue;
            }
            if deg < best_deg {
                best_deg = deg;
                best_col = Some(c);
                if deg == 1 {
                    break;
                }
            }
        }

        let Some(piv_col) = best_col else {
            break;
        };
        eliminated[piv_col] = true;

        // Degree-1 variable: its single equation cannot constrain any other variable -> peel!
        if best_deg == 1 {
            let ri = col_rows[piv_col][0];
            rows[ri].active = false;
            continue;
        }

        // Choose sparsest active row containing piv_col as pivot row.
        let piv_ri = *col_rows[piv_col]
            .iter()
            .min_by_key(|&&ri| rows[ri].terms.len())
            .unwrap();
        rows[piv_ri].active = false;

        let piv_terms = std::mem::take(&mut rows[piv_ri].terms);
        let piv_bx = rows[piv_ri].bx;
        let piv_by = rows[piv_ri].by;

        let piv_coeff = piv_terms
            .iter()
            .find(|&&(c, _)| c == piv_col as u32)
            .unwrap()
            .1;
        let piv_inv = inv_mod(piv_coeff);

        let targets = std::mem::take(&mut col_rows[piv_col]);
        for ri in targets {
            if ri == piv_ri || !rows[ri].active {
                continue;
            }
            let row_coeff = match rows[ri].terms.binary_search_by_key(&(piv_col as u32), |&(c, _)| c)
            {
                Ok(pos) => rows[ri].terms[pos].1,
                Err(_) => continue,
            };
            let factor = mul_mod(row_coeff, piv_inv);

            // Merge-subtract: row -= factor * piv_row
            scratch.clear();
            let mut i = 0usize;
            let mut j = 0usize;
            let r_terms = &rows[ri].terms;
            while i < r_terms.len() && j < piv_terms.len() {
                let (rc, rv) = r_terms[i];
                let (pc, pv) = piv_terms[j];
                if rc < pc {
                    scratch.push((rc, rv));
                    i += 1;
                } else if pc < rc {
                    let nv = sub_mod(0, mul_mod(factor, pv));
                    if nv != 0 {
                        scratch.push((pc, nv));
                        col_rows[pc as usize].push(ri);
                    }
                    j += 1;
                } else {
                    let nv = sub_mod(rv, mul_mod(factor, pv));
                    if nv != 0 {
                        scratch.push((rc, nv));
                    }
                    i += 1;
                    j += 1;
                }
            }
            while i < r_terms.len() {
                scratch.push(r_terms[i]);
                i += 1;
            }
            while j < piv_terms.len() {
                let (pc, pv) = piv_terms[j];
                let nv = sub_mod(0, mul_mod(factor, pv));
                if nv != 0 {
                    scratch.push((pc, nv));
                    col_rows[pc as usize].push(ri);
                }
                j += 1;
            }

            rows[ri].terms.clear();
            rows[ri].terms.extend_from_slice(&scratch);
            rows[ri].bx = sub_mod(rows[ri].bx, mul_mod(factor, piv_bx));
            rows[ri].by = sub_mod(rows[ri].by, mul_mod(factor, piv_by));

            if rows[ri].terms.is_empty() {
                rows[ri].active = false;
            } else if let Some((rx_x, rx_y)) = extract_if_solved(&rows[ri]) {
                return (
                    rx_x + dsu.dx[target_id as usize] - dsu.dx[zero_id as usize],
                    rx_y + dsu.dy[target_id as usize] - dsu.dy[zero_id as usize],
                );
            }
        }
    }

    panic!("Target location could not be uniquely determined");
}

pub fn solve(input: &str) -> ((i64, i64), Option<(i64, i64)>) {
    let mut name_to_id: FastMap<u64, u32> = FastMap::default();
    // ID 0 is the virtual origin node (__ZERO__).
    let zero_id = 0u32;
    let mut next_id = 1u32;

    let mut get_id = |name: &[u8]| -> u32 {
        let key = encode_name(name);
        *name_to_id.entry(key).or_insert_with(|| {
            let id = next_id;
            next_id += 1;
            id
        })
    };

    let mut offsets: Vec<(u32, u32, i64, i64)> = Vec::new();
    let mut mids: Vec<(u32, u32, u32)> = Vec::new();

    for line in input.as_bytes().split(|&b| b == b'\n') {
        let line = line.strip_suffix(b"\r").unwrap_or(line);
        if line.is_empty() {
            continue;
        }
        let mut parts = line.split(|&b| b == b' ').filter(|s| !s.is_empty());
        let lhs = parts.next().unwrap();
        let _is = parts.next().unwrap();
        let third = parts.next().unwrap();

        let lhs_id = get_id(lhs);
        if third == b"at" {
            let (x, y) = parse_pair(parts.next().unwrap());
            offsets.push((lhs_id, zero_id, x, y));
        } else if third == b"between" {
            let a = get_id(parts.next().unwrap());
            let _and = parts.next().unwrap();
            let b = get_id(parts.next().unwrap());
            mids.push((lhs_id, a, b));
        } else {
            let (dx, dy) = parse_pair(third);
            let _from = parts.next().unwrap();
            let src = get_id(parts.next().unwrap());
            offsets.push((lhs_id, src, dx, dy));
        }
    }

    let mut dsu = PotentialDsu::new(next_id as usize);
    for &(dst, src, dx, dy) in &offsets {
        dsu.union(dst, src, dx, dy);
    }

    // Contract all midpoint constraints that become pure offset edges after DSU merges.
    loop {
        let mut changed = false;
        for &(z, a, b) in &mids {
            let rz = dsu.find(z);
            let ra = dsu.find(a);
            let rb = dsu.find(b);
            if rz == ra && ra == rb {
                continue;
            }
            let ozx = dsu.dx[z as usize];
            let ozy = dsu.dy[z as usize];
            let oax = dsu.dx[a as usize];
            let oay = dsu.dy[a as usize];
            let obx = dsu.dx[b as usize];
            let oby = dsu.dy[b as usize];

            if ra == rb {
                let nx = oax + obx - 2 * ozx;
                let ny = oay + oby - 2 * ozy;
                debug_assert!(nx % 2 == 0 && ny % 2 == 0);
                if dsu.union(rz, ra, nx / 2, ny / 2) {
                    changed = true;
                }
            } else if rz == ra {
                if dsu.union(rb, rz, 2 * ozx - oax - obx, 2 * ozy - oay - oby) {
                    changed = true;
                }
            } else if rz == rb {
                if dsu.union(ra, rz, 2 * ozx - obx - oax, 2 * ozy - oby - oay) {
                    changed = true;
                }
            }
        }
        if !changed {
            break;
        }
    }

    let shovel_id = *name_to_id
        .get(&encode_name(b"SHOVEL"))
        .expect("SHOVEL not found");
    let ans1 = solve_for_target(&mut dsu, &mids, zero_id, shovel_id);

    let ans2 = name_to_id
        .get(&encode_name(b"X"))
        .copied()
        .map(|x_id| solve_for_target(&mut dsu, &mids, zero_id, x_id));

    (ans1, ans2)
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
    let ((x1, y1), ans2) = solve(&input);
    let elapsed = start.elapsed();
    println!("Part 1: {x1},{y1}");
    if let Some((x2, y2)) = ans2 {
        println!("Part 2: {x2},{y2}");
    }
    println!("Total time: {elapsed:?}");
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_part1_example() {
        let ex = "\
A is at 10606,13707
B is +17,-161 from A
C is -91,+60 from D
E is at 10379,13888
G is +0,-0 from H
SHOVEL is between F and C
F is at 9960,13817
D is between E and B
";
        assert_eq!(solve(ex).0, (10185, 13797));
    }

    #[test]
    fn test_coupled_linear_system_with_free_vars() {
        // Coupled midpoint cycle that cannot be solved by sequential propagation alone,
        // plus an unconstrained free variable U:
        //   P = (0, 0), Q = (12, 6)
        //   X = (4, 2), Y = (8, 4)
        //   X is between P and Y  (2X - Y = (0,0))
        //   Y is between X and Q  (2Y - X = (12,6))
        //   W is between X and U  (free dangling variable U)
        let ex = "\
P is at 0,0
Q is at 12,6
SHOVEL is +1,+1 from P
X is between P and Y
Y is between X and Q
W is between X and U
";
        assert_eq!(solve(ex), ((1, 1), Some((4, 2))));
    }
}
