use std::collections::VecDeque;
use std::env;
use std::fs;
use std::io::{self, Read};
use std::time::Instant;

const DIRS: [(isize, isize); 4] = [(-1, 0), (1, 0), (0, -1), (0, 1)];

struct RobotMaze {
    n: usize,
    start: u16,
    is_tree: bool,
    trans: Vec<[u16; 4]>,
    parent: Vec<u16>,
    pdir: Vec<u8>,
    depth: Vec<u16>,
    min_dir: Vec<[u16; 4]>,
}

struct Region {
    robots: Vec<RobotMaze>,
}

fn parse_regions(input: &str) -> Vec<Region> {
    let mut regions = Vec::new();
    let mut lines: Vec<&[u8]> = Vec::new();

    for raw_line in input.lines().chain(std::iter::once("")) {
        let line = raw_line.trim().as_bytes();
        if line.is_empty() {
            if !lines.is_empty() {
                regions.push(parse_region(&lines));
                lines.clear();
            }
        } else {
            lines.push(line);
        }
    }

    regions
}

fn parse_region(lines: &[&[u8]]) -> Region {
    let h = lines.len();
    let w = lines[0].len();
    let total = h * w;
    let mut cell_id = vec![u16::MAX; total];
    let mut order: Vec<usize> = Vec::new();
    let mut robots = Vec::new();

    for r in 0..h {
        for c in 0..w {
            if lines[r][c] == b'S' {
                let s_pos = r * w + c;
                if cell_id[s_pos] != u16::MAX {
                    continue;
                }

                // Single BFS from S so goal = 0 and parent[u] < u in BFS order.
                order.clear();
                order.push(s_pos);
                cell_id[s_pos] = 0;

                let mut parent = vec![0u16];
                let mut pdir = vec![0u8];
                let mut depth = vec![0u16];
                let mut start = u16::MAX;

                let mut qh = 0;
                while qh < order.len() {
                    let v_pos = order[qh];
                    let v = qh as u16;
                    qh += 1;
                    let vr = v_pos / w;
                    let vc = v_pos % w;
                    if lines[vr][vc] == b'@' {
                        start = v;
                    }
                    let next_depth = depth[v as usize] + 1;
                    // Neighbor u moves to v via direction d => u = v - DIRS[d].
                    for (d, &(dr, dc)) in DIRS.iter().enumerate() {
                        let ur = vr as isize - dr;
                        let uc = vc as isize - dc;
                        if ur >= 0 && ur < h as isize && uc >= 0 && uc < w as isize {
                            let upos = ur as usize * w + uc as usize;
                            if lines[ur as usize][uc as usize] != b'#' && cell_id[upos] == u16::MAX {
                                let u = order.len() as u16;
                                cell_id[upos] = u;
                                parent.push(v);
                                pdir.push(d as u8);
                                depth.push(next_depth);
                                order.push(upos);
                            }
                        }
                    }
                }
                assert_ne!(start, u16::MAX, "Shelter has no reachable robot");

                let n = order.len();
                let mut trans = vec![[0u16; 4]; n];
                let mut directed_edges = 0usize;
                for (u, &pos) in order.iter().enumerate() {
                    let ur = pos / w;
                    let uc = pos % w;
                    for (d, &(dr, dc)) in DIRS.iter().enumerate() {
                        let nr = ur as isize + dr;
                        let nc = uc as isize + dc;
                        if nr >= 0 && nr < h as isize && nc >= 0 && nc < w as isize {
                            let npos = nr as usize * w + nc as usize;
                            let nid = cell_id[npos];
                            if nid != u16::MAX {
                                trans[u][d] = nid;
                                directed_edges += 1;
                                continue;
                            }
                        }
                        trans[u][d] = u as u16;
                    }
                }

                let is_tree = directed_edges == 2 * (n - 1);

                // Compute per-direction minimum step counts to goal (0).
                let mut min_dir = vec![[0u16; 4]; n];
                if is_tree {
                    for u in 1..n {
                        let p = parent[u] as usize;
                        min_dir[u] = min_dir[p];
                        min_dir[u][pdir[u] as usize] += 1;
                    }
                } else {
                    let mut rev = vec![[([0u16; 2], 0u8); 4]; n];
                    for u in 0..n {
                        for d in 0..4 {
                            let v = trans[u][d] as usize;
                            let (arr, cnt) = &mut rev[v][d];
                            arr[*cnt as usize] = u as u16;
                            *cnt += 1;
                        }
                    }
                    let mut dq = VecDeque::with_capacity(n);
                    let mut dist = vec![u16::MAX; n];
                    for target_d in 0..4 {
                        dist.fill(u16::MAX);
                        dist[0] = 0;
                        dq.clear();
                        dq.push_back(0u16);
                        while let Some(v) = dq.pop_front() {
                            let dv = dist[v as usize];
                            for d in 0..4 {
                                let wgt = u16::from(d == target_d);
                                let (arr, cnt) = rev[v as usize][d];
                                for idx in 0..cnt as usize {
                                    let u = arr[idx];
                                    let nd = dv + wgt;
                                    if nd < dist[u as usize] {
                                        dist[u as usize] = nd;
                                        if wgt == 0 {
                                            dq.push_front(u);
                                        } else {
                                            dq.push_back(u);
                                        }
                                    }
                                }
                            }
                        }
                        for u in 0..n {
                            min_dir[u][target_d] = dist[u];
                        }
                    }
                }

                robots.push(RobotMaze {
                    n,
                    start,
                    is_tree,
                    trans,
                    parent,
                    pdir,
                    depth,
                    min_dir,
                });
            }
        }
    }

    Region { robots }
}

/// Fast open-addressed hash table mapping packed u64 state -> u16 g-score.
struct StateMap {
    keys: Vec<u64>,
    vals: Vec<u16>,
    mask: usize,
    len: usize,
}

impl StateMap {
    fn with_capacity(cap_pow2: usize) -> Self {
        let cap = cap_pow2.next_power_of_two().max(64);
        Self {
            keys: vec![u64::MAX; cap],
            vals: vec![u16::MAX; cap],
            mask: cap - 1,
            len: 0,
        }
    }

    #[inline(always)]
    fn hash(k: u64) -> usize {
        let x = k.wrapping_mul(0x9E37_79B9_7F4A_7C15);
        (x ^ (x >> 32)) as usize
    }

    #[inline(always)]
    fn get(&self, key: u64) -> u16 {
        let mut idx = Self::hash(key) & self.mask;
        loop {
            let k = self.keys[idx];
            if k == key {
                return self.vals[idx];
            }
            if k == u64::MAX {
                return u16::MAX;
            }
            idx = (idx + 1) & self.mask;
        }
    }

    #[inline(always)]
    fn insert_if_better(&mut self, key: u64, val: u16) -> bool {
        if (self.len + 1) * 10 >= self.keys.len() * 7 {
            self.grow();
        }
        let mut idx = Self::hash(key) & self.mask;
        loop {
            let k = self.keys[idx];
            if k == key {
                if val < self.vals[idx] {
                    self.vals[idx] = val;
                    return true;
                }
                return false;
            }
            if k == u64::MAX {
                self.keys[idx] = key;
                self.vals[idx] = val;
                self.len += 1;
                return true;
            }
            idx = (idx + 1) & self.mask;
        }
    }

    fn grow(&mut self) {
        let new_cap = self.keys.len() * 2;
        let new_mask = new_cap - 1;
        let mut new_keys = vec![u64::MAX; new_cap];
        let mut new_vals = vec![u16::MAX; new_cap];
        for i in 0..self.keys.len() {
            let k = self.keys[i];
            if k != u64::MAX {
                let mut idx = Self::hash(k) & new_mask;
                while new_keys[idx] != u64::MAX {
                    idx = (idx + 1) & new_mask;
                }
                new_keys[idx] = k;
                new_vals[idx] = self.vals[i];
            }
        }
        self.keys = new_keys;
        self.vals = new_vals;
        self.mask = new_mask;
    }
}

type RevAdj = Vec<[([u16; 2], u8); 4]>;

fn build_rev(r: &RobotMaze) -> RevAdj {
    let mut rev = vec![[([0u16; 2], 0u8); 4]; r.n];
    for u in 0..r.n {
        for d in 0..4 {
            let v = r.trans[u][d] as usize;
            let (arr, cnt) = &mut rev[v][d];
            arr[*cnt as usize] = u as u16;
            *cnt += 1;
        }
    }
    rev
}

/// Exact pairwise backward BFS PDB using prebuilt reverse adjacency and reusable queue.
fn compute_pair_pdb(
    na: usize,
    nb: usize,
    rev_a: &RevAdj,
    rev_b: &RevAdj,
    queue: &mut Vec<(u16, u16)>,
    out: &mut Vec<u16>,
) -> usize {
    let offset = out.len();
    out.resize(offset + na * nb, u16::MAX);
    let dist = &mut out[offset..offset + na * nb];

    queue.clear();
    dist[0] = 0;
    queue.push((0, 0));
    let mut head = 0;

    while head < queue.len() {
        let (va, vb) = queue[head];
        head += 1;
        let nd = dist[va as usize * nb + vb as usize] + 1;
        let ra = &rev_a[va as usize];
        let rb = &rev_b[vb as usize];
        for d in 0..4 {
            let (ua_arr, ua_cnt) = ra[d];
            let (ub_arr, ub_cnt) = rb[d];
            for ia in 0..ua_cnt as usize {
                let ua = ua_arr[ia];
                let base = ua as usize * nb;
                for ib in 0..ub_cnt as usize {
                    let ub = ub_arr[ib];
                    let nst = base + ub as usize;
                    if dist[nst] == u16::MAX {
                        dist[nst] = nd;
                        queue.push((ua, ub));
                    }
                }
            }
        }
    }

    offset
}

/// Full pairwise branchless Tree-SCS table for medium-sized tree mazes.
fn compute_pair_tree_scs(a: &RobotMaze, b: &RobotMaze, out: &mut Vec<u16>) -> usize {
    let na = a.n;
    let nb = b.n;
    let offset = out.len();
    out.resize(offset + na * nb, 0);
    let lcs = &mut out[offset..offset + na * nb];

    for ua in 1..na {
        let pa = a.parent[ua] as usize;
        let da = a.pdir[ua];
        let row = ua * nb;
        let prow = pa * nb;
        for ub in 1..nb {
            let pb = b.parent[ub] as usize;
            let m = lcs[prow + ub].max(lcs[row + pb]);
            lcs[row + ub] = m.max(lcs[prow + pb] + u16::from(da == b.pdir[ub]));
        }
    }
    for ua in 0..na {
        let da = a.depth[ua];
        let row = ua * nb;
        for ub in 0..nb {
            lcs[row + ub] = da + b.depth[ub] - lcs[row + ub];
        }
    }
    offset
}

/// Specialized Dial's bucketed A* with flat-arena branchless lazy Tree-SCS for 2 tree mazes.
fn solve_pair_trees_lazy_scs(r0: &RobotMaze, r1: &RobotMaze) -> u64 {
    // Orient so the shorter-path robot is the outer lazy-row axis (fewer rows computed).
    let (a, b) = if r0.depth[r0.start as usize] <= r1.depth[r1.start as usize] {
        (r0, r1)
    } else {
        (r1, r0)
    };

    let na = a.n;
    let nb = b.n;
    let mut row_off = vec![usize::MAX; na];
    let mut lcs_pool: Vec<u16> = Vec::with_capacity((a.depth[a.start as usize] as usize + 64) * nb);
    // Row 0 (goal) is all zeros.
    row_off[0] = 0;
    lcs_pool.resize(nb, 0);
    let mut anc_stack: Vec<usize> = Vec::with_capacity(na);

    let ensure_row = |u1: usize,
                      row_off: &mut [usize],
                      lcs_pool: &mut Vec<u16>,
                      anc_stack: &mut Vec<usize>| {
        if row_off[u1] != usize::MAX {
            return;
        }
        anc_stack.clear();
        let mut cur = u1;
        while row_off[cur] == usize::MAX {
            anc_stack.push(cur);
            cur = a.parent[cur] as usize;
        }
        while let Some(u) = anc_stack.pop() {
            let po = row_off[a.parent[u] as usize];
            let du = a.pdir[u];
            let ro = lcs_pool.len();
            row_off[u] = ro;
            lcs_pool.resize(ro + nb, 0);

            let (prefix, cur_row) = lcs_pool.split_at_mut(ro);
            let prow = &prefix[po..po + nb];
            for u2 in 1..nb {
                let p2 = b.parent[u2] as usize;
                let m = prow[u2].max(cur_row[p2]);
                cur_row[u2] = m.max(prow[p2] + u16::from(du == b.pdir[u2]));
            }
        }
    };

    let start_key = ((a.start as u64) << 16) | (b.start as u64);
    if start_key == 0 {
        return 0;
    }

    ensure_row(a.start as usize, &mut row_off, &mut lcs_pool, &mut anc_stack);
    let h0 = a.depth[a.start as usize] + b.depth[b.start as usize]
        - lcs_pool[row_off[a.start as usize] + b.start as usize];

    let mut gscore = StateMap::with_capacity(16384);
    gscore.insert_if_better(start_key, 0);

    let f_min = h0 as usize;
    let mut buckets: Vec<Vec<(u32, u16)>> = vec![Vec::new(); 64];
    buckets[0].push((start_key as u32, 0));
    let mut cur_b = 0usize;

    loop {
        while cur_b < buckets.len() && buckets[cur_b].is_empty() {
            cur_b += 1;
        }
        let (st, g) = buckets[cur_b].pop().expect("No solution found");
        if st == 0 {
            return g as u64;
        }
        let key = st as u64;
        if g != gscore.get(key) {
            continue;
        }

        let u1 = (st >> 16) as usize;
        let u2 = (st & 0xFFFF) as usize;
        let ng = g + 1;
        let t1 = a.trans[u1];
        let t2 = b.trans[u2];

        for d in 0..4 {
            let nu1 = t1[d] as usize;
            let nu2 = t2[d] as usize;
            if nu1 == u1 && nu2 == u2 {
                continue;
            }
            let nst = ((nu1 as u32) << 16) | (nu2 as u32);
            if gscore.insert_if_better(nst as u64, ng) {
                ensure_row(nu1, &mut row_off, &mut lcs_pool, &mut anc_stack);
                let nh = a.depth[nu1] + b.depth[nu2] - lcs_pool[row_off[nu1] + nu2];
                let b_idx = (ng + nh) as usize - f_min;
                if b_idx >= buckets.len() {
                    buckets.resize_with(b_idx + 16, Vec::new);
                }
                buckets[b_idx].push((nst, ng));
            }
        }
    }
}

fn part1_region(reg: &Region) -> u64 {
    reg.robots.iter().map(|r| r.depth[r.start as usize] as u64).sum()
}

fn part2_region(reg: &Region) -> u64 {
    let k = reg.robots.len();
    if k == 0 {
        return 0;
    }
    if k == 1 {
        return reg.robots[0].depth[reg.robots[0].start as usize] as u64;
    }
    if k == 2 && reg.robots[0].is_tree && reg.robots[1].is_tree {
        return solve_pair_trees_lazy_scs(&reg.robots[0], &reg.robots[1]);
    }

    let max_n = reg.robots.iter().map(|r| r.n).max().unwrap();
    let bits = (max_n.next_power_of_two().trailing_zeros() as usize).max(1);
    assert!(
        k * bits <= 64,
        "State exceeds 64 bits (k={k}, bits={bits})"
    );
    let mask = (1u64 << bits) - 1;

    // Precompute pairwise lower-bound tables into one contiguous arena.
    let mut revs: Vec<Option<RevAdj>> = vec![None; k];
    let mut pdb_queue: Vec<(u16, u16)> = Vec::new();
    let mut pair_arena: Vec<u16> = Vec::new();
    let mut pairs: Vec<(usize, usize, usize, usize)> = Vec::new(); // (i, j, nj, offset)

    for i in 0..k {
        for j in (i + 1)..k {
            let ri = &reg.robots[i];
            let rj = &reg.robots[j];
            if ri.n <= 40 && rj.n <= 40 {
                if revs[i].is_none() {
                    revs[i] = Some(build_rev(ri));
                }
                if revs[j].is_none() {
                    revs[j] = Some(build_rev(rj));
                }
                let off = compute_pair_pdb(
                    ri.n,
                    rj.n,
                    revs[i].as_ref().unwrap(),
                    revs[j].as_ref().unwrap(),
                    &mut pdb_queue,
                    &mut pair_arena,
                );
                pairs.push((i, j, rj.n, off));
            } else if ri.is_tree && rj.is_tree && ri.n * rj.n <= 40_000 {
                let off = compute_pair_tree_scs(ri, rj, &mut pair_arena);
                pairs.push((i, j, rj.n, off));
            } else if ri.n * rj.n <= 40_000 {
                if revs[i].is_none() {
                    revs[i] = Some(build_rev(ri));
                }
                if revs[j].is_none() {
                    revs[j] = Some(build_rev(rj));
                }
                let off = compute_pair_pdb(
                    ri.n,
                    rj.n,
                    revs[i].as_ref().unwrap(),
                    revs[j].as_ref().unwrap(),
                    &mut pdb_queue,
                    &mut pair_arena,
                );
                pairs.push((i, j, rj.n, off));
            }
        }
    }

    let heur = |pos: &[usize]| -> u16 {
        let mut m0 = 0u16;
        let mut m1 = 0u16;
        let mut m2 = 0u16;
        let mut m3 = 0u16;
        for i in 0..k {
            let md = reg.robots[i].min_dir[pos[i]];
            if md[0] > m0 {
                m0 = md[0];
            }
            if md[1] > m1 {
                m1 = md[1];
            }
            if md[2] > m2 {
                m2 = md[2];
            }
            if md[3] > m3 {
                m3 = md[3];
            }
        }
        let mut h = m0 + m1 + m2 + m3;
        for &(i, j, nj, off) in &pairs {
            let v = pair_arena[off + pos[i] * nj + pos[j]];
            if v > h {
                h = v;
            }
        }
        h
    };

    let mut pos = [0usize; 32];
    let mut npos = [0usize; 32];
    let mut start_key = 0u64;
    for i in 0..k {
        let s = reg.robots[i].start as usize;
        pos[i] = s;
        start_key |= (s as u64) << (i * bits);
    }

    if start_key == 0 {
        return 0;
    }

    let h0 = heur(&pos[..k]);
    let f_min = h0 as usize;
    let mut gscore = StateMap::with_capacity(4096);
    gscore.insert_if_better(start_key, 0);

    let mut buckets: Vec<Vec<(u64, u16)>> = vec![Vec::new(); 64];
    buckets[0].push((start_key, 0));
    let mut cur_b = 0usize;

    loop {
        while cur_b < buckets.len() && buckets[cur_b].is_empty() {
            cur_b += 1;
        }
        let (key, g) = buckets[cur_b].pop().expect("No solution found");
        if key == 0 {
            return g as u64;
        }
        if g != gscore.get(key) {
            continue;
        }

        for i in 0..k {
            pos[i] = ((key >> (i * bits)) & mask) as usize;
        }

        let ng = g + 1;
        for d in 0..4 {
            let mut nkey = 0u64;
            for i in 0..k {
                let nu = reg.robots[i].trans[pos[i]][d] as usize;
                npos[i] = nu;
                nkey |= (nu as u64) << (i * bits);
            }
            if nkey == key {
                continue;
            }
            if gscore.insert_if_better(nkey, ng) {
                let nh = heur(&npos[..k]);
                let b_idx = (ng + nh) as usize - f_min;
                if b_idx >= buckets.len() {
                    buckets.resize_with(b_idx + 16, Vec::new);
                }
                buckets[b_idx].push((nkey, ng));
            }
        }
    }
}

pub fn solve(input: &str) -> (u128, u128) {
    let regions = parse_regions(input);
    let mut p1 = 1u128;
    let mut p2 = 1u128;
    for reg in &regions {
        p1 *= part1_region(reg) as u128;
        p2 *= part2_region(reg) as u128;
    }
    (p1, p2)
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

    const EXAMPLE: &str = "\
###################
#@#...#@....#@....#
#.#.#.#.###.#.#####
#...#.#.#.#.#.#...#
#.#####.#.#.#.#.#.#
#....S#...#S#...#S#
###################

#########################
#@..#.#@....#@..#.#@....#
#.###.#.#####.#.#.#####.#
#.....#.#...#.#.#.#.#...#
#####.#.#.###.###.#.#.###
#....S#....S#....S#....S#
#########################

#########################
#@..#...#@....#.#@......#
#.#.#.#.#.#####.#.#.#####
#.#...#.#.#.....#.#.....#
#.#######.#.###.#.#####.#
#...#...#.#...#.#.#...#.#
#.#.#.###.###.#.#.###.#.#
#.#....S#.....#S#...#..S#
#########################
";

    #[test]
    fn test_official_examples_both_parts() {
        let regions = parse_regions(EXAMPLE);
        assert_eq!(part1_region(&regions[0]), 28);
        assert_eq!(part1_region(&regions[1]), 36);
        assert_eq!(part1_region(&regions[2]), 48);

        assert_eq!(part2_region(&regions[0]), 21);
        assert_eq!(part2_region(&regions[1]), 16);
        assert_eq!(part2_region(&regions[2]), 34);

        assert_eq!(solve(EXAMPLE), (48384, 11424));
    }

    #[test]
    fn test_edge_cases_cyclic_and_two_robots() {
        let cyclic = "\
###########
#@..#.#@..#
#...#.#.#.#
#..S#.#..S#
###########
";
        let regions = parse_regions(cyclic);
        assert!(!regions[0].robots[0].is_tree);
        assert_eq!(part1_region(&regions[0]), 8);
        assert_eq!(part2_region(&regions[0]), 4);
    }
}
