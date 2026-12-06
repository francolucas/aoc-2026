use std::env;
use std::fs;
use std::io::{self, Read};
use std::time::Instant;

const DEFAULT_ANCHORS: [(i32, i32); 3] = [(47, 30), (29, 59), (56, 35)];
const DEFAULT_TARGET: u32 = 2026;

struct Graph {
    max_id: usize,
    node_count: usize,
    adj: Vec<[u32; 4]>,
    deg: Vec<u8>,
    present: Vec<u8>,
}

impl Graph {
    fn parse(input: &str) -> Self {
        let bytes = input.as_bytes();
        let mut edges: Vec<(u32, u32)> = Vec::with_capacity(bytes.len() / 3);
        let mut max_id = 0usize;

        let mut i = 0;
        let len = bytes.len();
        while i < len {
            while i < len && !bytes[i].is_ascii_digit() {
                i += 1;
            }
            if i >= len {
                break;
            }
            let mut u = 0u32;
            while i < len {
                let d = bytes[i].wrapping_sub(b'0');
                if d < 10 {
                    u = u * 10 + d as u32;
                    i += 1;
                } else {
                    break;
                }
            }
            if (u as usize) > max_id {
                max_id = u as usize;
            }

            while i < len && bytes[i] != b'\n' {
                if bytes[i].is_ascii_digit() {
                    let mut v = 0u32;
                    while i < len {
                        let d = bytes[i].wrapping_sub(b'0');
                        if d < 10 {
                            v = v * 10 + d as u32;
                            i += 1;
                        } else {
                            break;
                        }
                    }
                    if (v as usize) > max_id {
                        max_id = v as usize;
                    }
                    edges.push((u, v));
                } else {
                    i += 1;
                }
            }
        }

        let size = max_id + 1;
        let mut adj = vec![[0u32; 4]; size];
        let mut deg = vec![0u8; size];
        let mut present = vec![0u8; size];

        #[inline]
        fn add_dir(adj: &mut [[u32; 4]], deg: &mut [u8], u: usize, v: u32) {
            let d = deg[u] as usize;
            for k in 0..d {
                if adj[u][k] == v {
                    return;
                }
            }
            adj[u][d] = v;
            deg[u] = (d + 1) as u8;
        }

        for (u, v) in edges {
            present[u as usize] = 1;
            present[v as usize] = 1;
            add_dir(&mut adj, &mut deg, u as usize, v);
            add_dir(&mut adj, &mut deg, v as usize, u);
        }

        let node_count = present.iter().filter(|&&p| p != 0).count();

        Self {
            max_id,
            node_count,
            adj,
            deg,
            present,
        }
    }

    fn bfs_dist(&self, start: u32, dist: &mut [u32], queue: &mut Vec<u32>) {
        dist.fill(u32::MAX);
        queue.clear();

        dist[start as usize] = 0;
        queue.push(start);

        let mut head = 0usize;
        while head < queue.len() {
            let u = queue[head] as usize;
            head += 1;
            let next_d = dist[u] + 1;

            let d = self.deg[u] as usize;
            let nbrs = self.adj[u];
            for k in 0..d {
                let v = nbrs[k] as usize;
                if dist[v] == u32::MAX {
                    dist[v] = next_d;
                    queue.push(v as u32);
                }
            }
        }
    }

    /// Reconstructs canonical grid coordinates via just two BFS runs from adjacent corners:
    ///   d0 = r + c,  d1 = r + (N - 1 - c)
    ///   => r = (d0 + d1 - (N - 1)) / 2,  c = (d0 - d1 + (N - 1)) / 2
    /// Center is uniquely the node with d0 == N - 1 and d1 == N - 1.
    fn solve(&self, anchors: [(i32, i32); 3], target_id: u32) -> (u32, (i32, i32)) {
        let size = self.max_id + 1;
        let side = (self.node_count as f64).sqrt().round() as u32;
        debug_assert_eq!((side * side) as usize, self.node_count);
        let span = side - 1;

        let mut corners = [0u32; 4];
        let mut corner_cnt = 0usize;
        for id in 0..size {
            if self.present[id] != 0 && self.deg[id] == 2 {
                corners[corner_cnt] = id as u32;
                corner_cnt += 1;
            }
        }
        debug_assert_eq!(corner_cnt, 4);

        let mut d0 = vec![u32::MAX; size];
        let mut d1 = vec![u32::MAX; size];
        let mut queue = Vec::with_capacity(self.node_count);

        self.bfs_dist(corners[0], &mut d0, &mut queue);

        // Pick one of the two corners adjacent along an edge to corners[0] (distance == N - 1).
        let adj_corner = corners[1..4]
            .iter()
            .copied()
            .find(|&c| d0[c as usize] == span)
            .expect("Expected adjacent corner at distance N - 1");

        self.bfs_dist(adj_corner, &mut d1, &mut queue);

        // Part 1: exact center is uniquely characterized by d0 == N - 1 and d1 == N - 1.
        let mut center = 0u32;
        for id in 0..size {
            if self.present[id] != 0 && d0[id] == span && d1[id] == span {
                center = id as u32;
                break;
            }
        }

        // Part 2: map canonical coordinates of IDs 1, 2, 3 to world anchors via D4 symmetry.
        let coord = |id: u32| -> (i32, i32) {
            let a = d0[id as usize] as i32;
            let b = d1[id as usize] as i32;
            let s = span as i32;
            ((a + b - s) / 2, (a - b + s) / 2)
        };

        let p1 = coord(1);
        let p2 = coord(2);
        let p3 = coord(3);
        let pt = coord(target_id);

        #[inline]
        fn apply_d4(sym: u8, (r, c): (i32, i32)) -> (i32, i32) {
            match sym {
                0 => (r, c),
                1 => (r, -c),
                2 => (-r, c),
                3 => (-r, -c),
                4 => (c, r),
                5 => (c, -r),
                6 => (-c, r),
                _ => (-c, -r),
            }
        }

        let mut target_world = (0, 0);
        let mut found = false;
        for sym in 0..8u8 {
            let t1 = apply_d4(sym, p1);
            let t2 = apply_d4(sym, p2);
            let t3 = apply_d4(sym, p3);
            let dx = anchors[0].0 - t1.0;
            let dy = anchors[0].1 - t1.1;
            if (t2.0 + dx, t2.1 + dy) == anchors[1] && (t3.0 + dx, t3.1 + dy) == anchors[2] {
                let tt = apply_d4(sym, pt);
                target_world = (tt.0 + dx, tt.1 + dy);
                found = true;
                break;
            }
        }
        assert!(found, "No D4 orientation matched the anchor coordinates");

        (center, target_world)
    }
}

pub fn solve_with_anchors(
    input: &str,
    anchors: [(i32, i32); 3],
    target_id: u32,
) -> (u32, (i32, i32)) {
    Graph::parse(input).solve(anchors, target_id)
}

pub fn solve(input: &str) -> (u32, (i32, i32)) {
    solve_with_anchors(input, DEFAULT_ANCHORS, DEFAULT_TARGET)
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
    let (ans1, (x, y)) = solve(&input);
    let elapsed = start.elapsed();
    println!("Part 1: {ans1}");
    println!("Part 2: {x},{y}");
    println!("Total time: {elapsed:?}");
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_example_both_parts() {
        let ex = "7-8\n6-9,8\n1-4,6\n5-7,6,2\n9-2,4\n3-1\n8-3\n";
        let (center, pos7) = solve_with_anchors(ex, [(11, 20), (10, 22), (12, 20)], 7);
        assert_eq!(center, 6);
        assert_eq!(pos7, (12, 22));
    }

    #[test]
    fn test_5x5_rotated_and_flipped() {
        // 5x5 grid with IDs 1..=25, swapping 3 and 6 so IDs 1=(0,0), 2=(0,1), 3=(1,0) are non-collinear.
        let id_at = |r: usize, c: usize| -> usize {
            let raw = r * 5 + c + 1;
            match raw {
                3 => 6,
                6 => 3,
                other => other,
            }
        };
        let mut s = String::new();
        for r in 0..5 {
            for c in 0..5 {
                let id = id_at(r, c);
                let mut nbrs = Vec::new();
                if c + 1 < 5 {
                    nbrs.push(id_at(r, c + 1).to_string());
                }
                if r + 1 < 5 {
                    nbrs.push(id_at(r + 1, c).to_string());
                }
                if !nbrs.is_empty() {
                    s.push_str(&format!("{id}-{}\n", nbrs.join(",")));
                }
            }
        }
        // World transform (r, c) -> (100 - c, 200 + r):
        // 1=(0,0) -> (100, 200), 2=(0,1) -> (99, 200), 3=(1,0) -> (100, 201), 25=(4,4) -> (96, 204).
        let (center, pos25) = solve_with_anchors(&s, [(100, 200), (99, 200), (100, 201)], 25);
        assert_eq!(center, 13);
        assert_eq!(pos25, (96, 204));
    }
}
