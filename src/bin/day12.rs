use std::cmp::Reverse;
use std::collections::BinaryHeap;
use std::env;
use std::fs;
use std::io::{self, Read};
use std::time::Instant;

const INF: u64 = u64::MAX / 4;

// Port indices: 0 = Top, 1 = Right, 2 = Bottom, 3 = Left.
const OPP: [usize; 4] = [2, 3, 0, 1];
const DR: [isize; 4] = [-1, 0, 1, 0];
const DC: [isize; 4] = [0, 1, 0, -1];

// 6 unordered pairs of 4 ports: (0,1), (0,2), (0,3), (1,2), (1,3), (2,3)
const PAIRS: [(usize, usize); 6] = [(0, 1), (0, 2), (0, 3), (1, 2), (1, 3), (2, 3)];

#[inline]
const fn pair_idx(a: usize, b: usize) -> usize {
    let (lo, hi) = if a < b { (a, b) } else { (b, a) };
    match (lo, hi) {
        (0, 1) => 0,
        (0, 2) => 1,
        (0, 3) => 2,
        (1, 2) => 3,
        (1, 3) => 4,
        (2, 3) => 5,
        _ => 0,
    }
}

struct Schematic {
    num_rooms: usize,
    n_rec: usize,
    rec_grids: Vec<u8>,       // flat: room_id * n_rec * n_rec + cell
    mun_dists: Vec<[u64; 6]>, // room_id -> 6 pairwise distances between T,R,B,L
    root_id: usize,
}

fn parse_schematic(input: &str) -> Schematic {
    let bytes = input.as_bytes();
    let len = bytes.len();
    let mut pos = 0;

    let mut char_to_id = [u8::MAX; 128];
    let mut raw_rooms: Vec<(Vec<&[u8]>, Vec<&[u8]>)> = Vec::with_capacity(64);

    while pos < len {
        while pos < len && bytes[pos] != b'R' {
            pos += 1;
        }
        if pos + 6 >= len {
            break;
        }
        if &bytes[pos..pos + 6] != b"Room \"" {
            pos += 1;
            continue;
        }
        let name = bytes[pos + 6];
        while pos < len && bytes[pos] != b'\n' {
            pos += 1;
        }
        while pos < len && (bytes[pos] == b'\n' || bytes[pos] == b'\r') {
            pos += 1;
        }

        let mut rec_lines = Vec::with_capacity(24);
        while pos < len && bytes[pos] != b'\n' && bytes[pos] != b'\r' {
            let start = pos;
            while pos < len && bytes[pos] != b'\n' && bytes[pos] != b'\r' {
                pos += 1;
            }
            rec_lines.push(&bytes[start..pos]);
            if pos < len && bytes[pos] == b'\r' {
                pos += 1;
            }
            if pos < len && bytes[pos] == b'\n' {
                pos += 1;
            }
        }

        while pos < len && (bytes[pos] == b'\n' || bytes[pos] == b'\r') {
            pos += 1;
        }

        let mut mun_lines = Vec::with_capacity(24);
        while pos < len && bytes[pos] != b'\n' && bytes[pos] != b'\r' {
            let start = pos;
            while pos < len && bytes[pos] != b'\n' && bytes[pos] != b'\r' {
                pos += 1;
            }
            mun_lines.push(&bytes[start..pos]);
            if pos < len && bytes[pos] == b'\r' {
                pos += 1;
            }
            if pos < len && bytes[pos] == b'\n' {
                pos += 1;
            }
        }

        let id = raw_rooms.len() as u8;
        char_to_id[name as usize] = id;
        raw_rooms.push((rec_lines, mun_lines));
    }

    let num_rooms = raw_rooms.len();
    let n_rec = raw_rooms[0].0.len();
    let mut rec_grids = Vec::with_capacity(num_rooms * n_rec * n_rec);
    let mut mun_dists = Vec::with_capacity(num_rooms);

    // Reusable BFS scratch buffers for mundane rooms
    let m_max = raw_rooms[0].1.len();
    let m_area = m_max * m_max;
    let mut seen_gen = vec![0u32; m_area];
    let mut dist_buf = vec![0u16; m_area];
    let mut queue = vec![0u16; m_area];
    let mut epoch = 0u32;

    for (rec_lines, mun_lines) in &raw_rooms {
        for line in rec_lines {
            for &b in *line {
                rec_grids.push(char_to_id[b as usize]);
            }
        }
        mun_dists.push(compute_mundane_dists(
            mun_lines,
            &mut seen_gen,
            &mut dist_buf,
            &mut queue,
            &mut epoch,
        ));
    }

    let root_id = char_to_id[b'T' as usize] as usize;
    Schematic {
        num_rooms,
        n_rec,
        rec_grids,
        mun_dists,
        root_id,
    }
}

fn compute_mundane_dists(
    grid: &[&[u8]],
    seen_gen: &mut Vec<u32>,
    dist_buf: &mut Vec<u16>,
    queue: &mut Vec<u16>,
    epoch: &mut u32,
) -> [u64; 6] {
    let m = grid.len();
    let area = m * m;
    if seen_gen.len() < area {
        seen_gen.resize(area, 0);
        dist_buf.resize(area, 0);
        queue.resize(area, 0);
    }

    let mut doors = [(0usize, 0usize); 4];
    for c in 0..m {
        if grid[0][c] == b'.' {
            doors[0] = (0, c);
        }
        if grid[m - 1][c] == b'.' {
            doors[2] = (m - 1, c);
        }
    }
    for r in 0..m {
        if grid[r][m - 1] == b'.' {
            doors[1] = (r, m - 1);
        }
        if grid[r][0] == b'.' {
            doors[3] = (r, 0);
        }
    }

    let mut out = [INF; 6];
    let mut skip_start = [false; 4];

    for start_side in 0..3 {
        if skip_start[start_side] {
            continue;
        }
        let (sr, sc) = doors[start_side];
        let (ir, ic) = match start_side {
            0 => (1, sc),
            1 => (sr, m - 2),
            2 => (m - 2, sc),
            _ => unreachable!(),
        };
        if grid[ir][ic] != b'.' {
            continue;
        }

        *epoch += 1;
        let cur_gen = *epoch;
        let s_idx = sr * m + sc;
        seen_gen[s_idx] = cur_gen;
        dist_buf[s_idx] = 0;
        queue[0] = s_idx as u16;
        let mut head = 0;
        let mut tail = 1;

        while head < tail {
            let u = queue[head] as usize;
            head += 1;
            let nd = dist_buf[u] + 1;
            let r = u / m;
            let c = u % m;

            if r > 0 {
                let v = u - m;
                if seen_gen[v] != cur_gen && grid[r - 1][c] == b'.' {
                    seen_gen[v] = cur_gen;
                    dist_buf[v] = nd;
                    queue[tail] = v as u16;
                    tail += 1;
                }
            }
            if r + 1 < m {
                let v = u + m;
                if seen_gen[v] != cur_gen && grid[r + 1][c] == b'.' {
                    seen_gen[v] = cur_gen;
                    dist_buf[v] = nd;
                    queue[tail] = v as u16;
                    tail += 1;
                }
            }
            if c > 0 {
                let v = u - 1;
                if seen_gen[v] != cur_gen && grid[r][c - 1] == b'.' {
                    seen_gen[v] = cur_gen;
                    dist_buf[v] = nd;
                    queue[tail] = v as u16;
                    tail += 1;
                }
            }
            if c + 1 < m {
                let v = u + 1;
                if seen_gen[v] != cur_gen && grid[r][c + 1] == b'.' {
                    seen_gen[v] = cur_gen;
                    dist_buf[v] = nd;
                    queue[tail] = v as u16;
                    tail += 1;
                }
            }
        }

        let mut reached_count = 0usize;
        let mut last_reached = 0usize;
        for end_side in (start_side + 1)..4 {
            let (er, ec) = doors[end_side];
            let e_idx = er * m + ec;
            if seen_gen[e_idx] == cur_gen {
                out[pair_idx(start_side, end_side)] = dist_buf[e_idx] as u64;
                reached_count += 1;
                last_reached = end_side;
            }
        }
        // If `start_side` only connects to a single other door, that door cannot reach any other doors either.
        if reached_count == 1 {
            skip_start[last_reached] = true;
        }
    }

    out
}

/// Precomputed per-room port component masks and canonical representatives (4 ports -> 4-bit masks).
#[derive(Clone, Copy)]
struct PortComp {
    mask: [u8; 4], // bitmask of ports in same component as port s
    rep: [u8; 4],  // canonical lowest port index in same component as port s
}

fn build_port_comps(conn: &[[bool; 6]]) -> Vec<PortComp> {
    conn.iter()
        .map(|c| {
            let mut mask = [0u8; 4];
            let mut rep = [0u8; 4];
            for s in 0..4 {
                let mut m = 1u8 << s;
                let mut r = s as u8;
                for ns in 0..4 {
                    if ns != s && c[pair_idx(s, ns)] {
                        m |= 1u8 << ns;
                        if (ns as u8) < r {
                            r = ns as u8;
                        }
                    }
                }
                mask[s] = m;
                rep[s] = r;
            }
            PortComp { mask, rep }
        })
        .collect()
}

struct LinearRule {
    pair: u8,
    steps: u64,
    term_start: u32,
    term_len: u16,
}

enum RoomPlan {
    Linear { rule_start: u32, rule_len: u8 },
    Dijkstra,
}

struct PlanSet {
    plans: Vec<RoomPlan>,
    rules: Vec<LinearRule>,
    terms: Vec<(u16, u32)>, // (child_room * 6 + child_pair, count)
}

struct PlanScratch {
    vis_gen: Vec<u32>,
    comp_id: Vec<u8>,
    par_sup: Vec<u16>,
    prev_entry: Vec<u16>,
    prev_exit: Vec<u16>,
    queue: Vec<u16>,
    temp_terms: Vec<u16>,
    epoch: u32,
}

impl PlanScratch {
    fn new(num_nodes: usize) -> Self {
        Self {
            vis_gen: vec![0; num_nodes],
            comp_id: vec![0; num_nodes],
            par_sup: vec![0; num_nodes],
            prev_entry: vec![0; num_nodes],
            prev_exit: vec![0; num_nodes],
            queue: vec![0; num_nodes],
            temp_terms: Vec::with_capacity(512),
            epoch: 0,
        }
    }
}

fn build_plan_set(schem: &Schematic, conn: &[[bool; 6]], scratch: &mut PlanScratch) -> PlanSet {
    let n = schem.n_rec;
    let mid = n / 2;
    let mid_nodes = [
        (0 * n + mid) * 4 + 0,
        (mid * n + (n - 1)) * 4 + 1,
        ((n - 1) * n + mid) * 4 + 2,
        (mid * n + 0) * 4 + 3,
    ];
    let comps = build_port_comps(conn);
    let stride = n * n;

    let mut plans = Vec::with_capacity(schem.num_rooms);
    let mut rules = Vec::with_capacity(schem.num_rooms * 4);
    let mut terms: Vec<(u16, u32)> = Vec::with_capacity(schem.num_rooms * 64);

    for r_id in 0..schem.num_rooms {
        let grid = &schem.rec_grids[r_id * stride..(r_id + 1) * stride];

        // 1. Check super-node acyclicity and label connected components of the 4 outer mid_nodes.
        scratch.epoch += 1;
        let cyc_gen = scratch.epoch;
        let mut has_cycle = false;
        let mut mid_comp = [u8::MAX; 4];
        let mut cur_comp_id = 0u8;

        'cycle_check: for side in 0..4 {
            let port = mid_nodes[side];
            let cell = port / 4;
            let room = grid[cell] as usize;
            let pc = comps[room];
            // If this outer port doesn't connect to any other port of its own border cell, it's a dead end.
            if pc.mask[side].count_ones() <= 1 {
                continue;
            }
            let start_sup = cell * 4 + pc.rep[side] as usize;
            if scratch.vis_gen[start_sup] == cyc_gen {
                mid_comp[side] = scratch.comp_id[start_sup];
                continue;
            }

            let cid = cur_comp_id;
            cur_comp_id += 1;
            mid_comp[side] = cid;
            scratch.vis_gen[start_sup] = cyc_gen;
            scratch.comp_id[start_sup] = cid;
            scratch.par_sup[start_sup] = u16::MAX;
            scratch.queue[0] = start_sup as u16;
            let mut head = 0;
            let mut tail = 1;

            while head < tail {
                let su = scratch.queue[head] as usize;
                head += 1;
                let u_cell = su / 4;
                let u_rep = su % 4;
                let mut mask = comps[grid[u_cell] as usize].mask[u_rep];
                let ur = (u_cell / n) as isize;
                let uc = (u_cell % n) as isize;

                while mask != 0 {
                    let s = mask.trailing_zeros() as usize;
                    mask &= mask - 1;
                    let nr = ur + DR[s];
                    let nc = uc + DC[s];
                    if nr < 0 || nr >= n as isize || nc < 0 || nc >= n as isize {
                        continue;
                    }
                    let ncell = (nr as usize) * n + (nc as usize);
                    let opp = OPP[s];
                    let npc = comps[grid[ncell] as usize];
                    // If the neighbor port is a dead end inside that cell, it doesn't extend anywhere
                    // (except possibly being one of the outer mid_nodes, already handled above).
                    if npc.mask[opp].count_ones() <= 1 {
                        continue;
                    }
                    let sv = ncell * 4 + npc.rep[opp] as usize;
                    if scratch.vis_gen[sv] != cyc_gen {
                        scratch.vis_gen[sv] = cyc_gen;
                        scratch.comp_id[sv] = cid;
                        scratch.par_sup[sv] = su as u16;
                        scratch.queue[tail] = sv as u16;
                        tail += 1;
                    } else if sv != scratch.par_sup[su] as usize {
                        has_cycle = true;
                        break 'cycle_check;
                    }
                }
            }
        }

        if has_cycle {
            plans.push(RoomPlan::Dijkstra);
            continue;
        }

        // 2. Acyclic: extract unique path rules for all connected pairs among the 4 mid_nodes.
        let rule_start = rules.len() as u32;
        let mut rule_len = 0u8;

        for (p_idx, &(s1, s2)) in PAIRS.iter().enumerate() {
            if mid_comp[s1] == u8::MAX || mid_comp[s1] != mid_comp[s2] {
                continue;
            }
            let start_port = mid_nodes[s1];
            let target_port = mid_nodes[s2];
            let start_sup = (start_port / 4) * 4 + comps[grid[start_port / 4] as usize].rep[s1] as usize;
            let target_sup = (target_port / 4) * 4 + comps[grid[target_port / 4] as usize].rep[s2] as usize;

            scratch.epoch += 1;
            let bfs_gen = scratch.epoch;
            scratch.vis_gen[start_sup] = bfs_gen;
            scratch.queue[0] = start_sup as u16;
            let mut head = 0;
            let mut tail = 1;
            let mut found = start_sup == target_sup;

            while head < tail && !found {
                let su = scratch.queue[head] as usize;
                head += 1;
                let u_cell = su / 4;
                let u_rep = su % 4;
                let mut mask = comps[grid[u_cell] as usize].mask[u_rep];
                let ur = (u_cell / n) as isize;
                let uc = (u_cell % n) as isize;

                while mask != 0 {
                    let s = mask.trailing_zeros() as usize;
                    mask &= mask - 1;
                    let nr = ur + DR[s];
                    let nc = uc + DC[s];
                    if nr < 0 || nr >= n as isize || nc < 0 || nc >= n as isize {
                        continue;
                    }
                    let ncell = (nr as usize) * n + (nc as usize);
                    let opp = OPP[s];
                    let npc = comps[grid[ncell] as usize];
                    if npc.mask[opp].count_ones() <= 1 {
                        continue;
                    }
                    let sv = ncell * 4 + npc.rep[opp] as usize;
                    if scratch.vis_gen[sv] != bfs_gen {
                        scratch.vis_gen[sv] = bfs_gen;
                        scratch.prev_exit[sv] = (u_cell * 4 + s) as u16;
                        scratch.prev_entry[sv] = (ncell * 4 + opp) as u16;
                        if sv == target_sup {
                            found = true;
                            break;
                        }
                        scratch.queue[tail] = sv as u16;
                        tail += 1;
                    }
                }
            }

            if !found {
                continue;
            }

            scratch.temp_terms.clear();
            let mut cur_sup = target_sup;
            let mut cur_exit_port = target_port;
            let mut steps = 0u64;

            while cur_sup != start_sup {
                let entry_port = scratch.prev_entry[cur_sup] as usize;
                let cell = entry_port / 4;
                let es = entry_port % 4;
                let xs = cur_exit_port % 4;
                if es != xs {
                    let room = grid[cell] as u16;
                    scratch.temp_terms.push(room * 6 + pair_idx(es, xs) as u16);
                }
                steps += 1;
                cur_exit_port = scratch.prev_exit[cur_sup] as usize;
                let prev_cell = cur_exit_port / 4;
                let prev_side = cur_exit_port % 4;
                cur_sup = prev_cell * 4 + comps[grid[prev_cell] as usize].rep[prev_side] as usize;
            }
            let es = start_port % 4;
            let xs = cur_exit_port % 4;
            if es != xs {
                let cell = start_port / 4;
                let room = grid[cell] as u16;
                scratch.temp_terms.push(room * 6 + pair_idx(es, xs) as u16);
            }

            scratch.temp_terms.sort_unstable();
            let term_start = terms.len() as u32;
            for &k in &scratch.temp_terms {
                if (terms.len() as u32) > term_start
                    && let Some(last) = terms.last_mut()
                    && last.0 == k
                {
                    last.1 += 1;
                } else {
                    terms.push((k, 1));
                }
            }
            let term_len = (terms.len() as u32 - term_start) as u16;

            rules.push(LinearRule {
                pair: p_idx as u8,
                steps,
                term_start,
                term_len,
            });
            rule_len += 1;
        }

        plans.push(RoomPlan::Linear {
            rule_start,
            rule_len,
        });
    }

    PlanSet {
        plans,
        rules,
        terms,
    }
}

fn dijkstra_room(n: usize, grid: &[u8], prev_d: &[[u64; 6]]) -> [u64; 6] {
    let mid = n / 2;
    let mid_nodes = [
        (0 * n + mid) * 4 + 0,
        (mid * n + (n - 1)) * 4 + 1,
        ((n - 1) * n + mid) * 4 + 2,
        (mid * n + 0) * 4 + 3,
    ];
    let num_nodes = n * n * 4;
    let mut dist = vec![INF; num_nodes];
    let mut heap = BinaryHeap::new();
    let mut out = [INF; 6];

    for s1 in 0..3 {
        dist.fill(INF);
        heap.clear();
        let start = mid_nodes[s1];
        dist[start] = 0;
        heap.push(Reverse((0u64, start)));

        while let Some(Reverse((d, u))) = heap.pop() {
            if d > dist[u] {
                continue;
            }
            let cell = u / 4;
            let s = u % 4;
            let room_d = &prev_d[grid[cell] as usize];
            for ns in 0..4 {
                if ns == s {
                    continue;
                }
                let w = room_d[pair_idx(s, ns)];
                if w < INF {
                    let v = cell * 4 + ns;
                    let nd = d + w;
                    if nd < dist[v] {
                        dist[v] = nd;
                        heap.push(Reverse((nd, v)));
                    }
                }
            }
            let r = (cell / n) as isize + DR[s];
            let c = (cell % n) as isize + DC[s];
            if r >= 0 && r < n as isize && c >= 0 && c < n as isize {
                let v = ((r as usize) * n + (c as usize)) * 4 + OPP[s];
                let nd = d + 1;
                if nd < dist[v] {
                    dist[v] = nd;
                    heap.push(Reverse((nd, v)));
                }
            }
        }

        for s2 in (s1 + 1)..4 {
            out[pair_idx(s1, s2)] = dist[mid_nodes[s2]];
        }
    }

    out
}

fn solve_depth(schem: &Schematic, expansions: usize) -> u64 {
    let num_rooms = schem.num_rooms;
    let stride = schem.n_rec * schem.n_rec;
    let mut cur_conn: Vec<[bool; 6]> = schem
        .mun_dists
        .iter()
        .map(|d| std::array::from_fn(|i| d[i] < INF))
        .collect();

    let mut scratch = PlanScratch::new(stride * 4);
    let mut plan_set = build_plan_set(schem, &cur_conn, &mut scratch);

    let mut cur = schem.mun_dists.clone();
    let mut next = vec![[INF; 6]; num_rooms];

    let total_levels = expansions + 1;
    for level in 0..total_levels {
        for r in 0..num_rooms {
            match plan_set.plans[r] {
                RoomPlan::Linear {
                    rule_start,
                    rule_len,
                } => {
                    let mut out = [INF; 6];
                    let rs = rule_start as usize;
                    for rule in &plan_set.rules[rs..rs + rule_len as usize] {
                        let ts = rule.term_start as usize;
                        let mut sum = rule.steps;
                        let mut ok = true;
                        for &(key, cnt) in &plan_set.terms[ts..ts + rule.term_len as usize] {
                            let val = cur[(key / 6) as usize][(key % 6) as usize];
                            if val >= INF {
                                ok = false;
                                break;
                            }
                            sum += val * cnt as u64;
                        }
                        if ok {
                            out[rule.pair as usize] = sum;
                        }
                    }
                    next[r] = out;
                }
                RoomPlan::Dijkstra => {
                    let grid = &schem.rec_grids[r * stride..(r + 1) * stride];
                    next[r] = dijkstra_room(schem.n_rec, grid, &cur);
                }
            }
        }
        std::mem::swap(&mut cur, &mut next);

        if level + 1 < total_levels {
            let mut changed = false;
            for r in 0..num_rooms {
                for p in 0..6 {
                    let c = cur[r][p] < INF;
                    if cur_conn[r][p] != c {
                        cur_conn[r][p] = c;
                        changed = true;
                    }
                }
            }
            if changed {
                plan_set = build_plan_set(schem, &cur_conn, &mut scratch);
            }
        }
    }

    cur[schem.root_id][pair_idx(3, 1)]
}

fn solve(input: &str) -> (u64, &'static str) {
    let schem = parse_schematic(input);
    let p1 = solve_depth(&schem, 8);
    let p2 = "Deliver The Supplies (24★)";
    (p1, p2)
}

fn main() {
    let input = match env::args().nth(1) {
        Some(path) => fs::read_to_string(&path).expect("failed to read input file"),
        None => {
            let mut buf = String::new();
            io::stdin()
                .read_to_string(&mut buf)
                .expect("failed to read stdin");
            buf
        }
    };

    let start = Instant::now();
    let (p1, p2) = solve(&input);
    let elapsed = start.elapsed();

    println!("Part 1: {p1}");
    println!("Part 2: {p2}");
    println!("Total time: {elapsed:?}");
}

#[cfg(test)]
mod tests {
    use super::*;

    const EXAMPLE: &str = r#"Room "T":

92tt9
2929t
TTt2T
ttt29
99t9t

##.##
##..#
..#..
#...#
##.##


Room "t":

t9tt9
9t2tt
t9t9t
tt22t
9tt29

##.##
##..#
..#..
#..##
##.##


Room "9":

92229
ttt9t
t2ttt
t9t29
9tt9t

##.##
###.#
..#..
#.###
##.##


Room "2":

92299
222t2
222t2
9t222
29229

##.##
#..##
..#..
##..#
##.##
"#;

    #[test]
    fn test_example_zero_expansions() {
        let schem = parse_schematic(EXAMPLE);
        assert_eq!(solve_depth(&schem, 0), 40);
    }

    #[test]
    fn test_example_one_expansion() {
        let schem = parse_schematic(EXAMPLE);
        assert_eq!(solve_depth(&schem, 1), 222);
    }

    #[test]
    fn test_example_part1() {
        assert_eq!(solve(EXAMPLE).0, 19_472_200);
    }
}
