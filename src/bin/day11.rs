use std::env;
use std::fs;
use std::io::{self, Read};
use std::time::Instant;

const TARGET_ITEM: i64 = 2026;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Op {
    Add(i64),
    SubFrom(i64),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Cond {
    Always,
    Lt(i64),
    Gt(i64),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Instr {
    op: Op,
    cond: Cond,
}

#[derive(Clone, Copy, Default)]
struct Layer {
    total: i128,
    delta: i128,
    lo: i128,
    hi: i128,
}

#[inline(always)]
fn parse_i64(bytes: &[u8], idx: &mut usize) -> i64 {
    let mut i = *idx;
    let neg = if i < bytes.len() && bytes[i] == b'-' {
        i += 1;
        true
    } else {
        false
    };
    let mut val: i64 = 0;
    while i < bytes.len() {
        let d = bytes[i].wrapping_sub(b'0');
        if d < 10 {
            val = val * 10 + d as i64;
            i += 1;
        } else {
            break;
        }
    }
    *idx = i;
    if neg { -val } else { val }
}

fn parse_program(input: &str) -> Vec<Instr> {
    let b = input.as_bytes();
    let len = b.len();
    let mut i = 0;
    let mut program = Vec::with_capacity(256);

    while i < len {
        while i < len && (b[i] == b'\n' || b[i] == b'\r' || b[i] == b' ' || b[i] == b'\t') {
            i += 1;
        }
        if i >= len {
            break;
        }
        // Skip "acc = "
        debug_assert!(b[i..].starts_with(b"acc = "));
        i += 6;

        let op = if b[i] == b'a' {
            // "acc + X"
            debug_assert!(b[i..].starts_with(b"acc + "));
            i += 6;
            Op::Add(parse_i64(b, &mut i))
        } else {
            // "X - acc"
            let x = parse_i64(b, &mut i);
            debug_assert!(b[i..].starts_with(b" - acc"));
            i += 6;
            Op::SubFrom(x)
        };

        let cond = if i + 1 < len && b[i] == b' ' && b[i + 1] == b'i' {
            // " if acc < Y" or " if acc > Y"
            debug_assert!(b[i..].starts_with(b" if acc "));
            i += 8;
            let cmp = b[i];
            i += 2;
            let y = parse_i64(b, &mut i);
            match cmp {
                b'<' => Cond::Lt(y),
                b'>' => Cond::Gt(y),
                _ => panic!("unexpected comparison operator"),
            }
        } else {
            Cond::Always
        };

        program.push(Instr { op, cond });
        while i < len && b[i] != b'\n' {
            i += 1;
        }
    }

    program
}

#[inline(always)]
fn run_program(program: &[Instr], init: i64) -> i64 {
    let mut acc = init;
    for &instr in program {
        let execute = match instr.cond {
            Cond::Always => true,
            Cond::Lt(y) => acc < y,
            Cond::Gt(y) => acc > y,
        };
        if execute {
            acc = match instr.op {
                Op::Add(x) => acc + x,
                Op::SubFrom(x) => x - acc,
            };
        }
    }
    acc
}

#[inline(always)]
fn inv_op_bounds(op: Op, l: i128, r: i128) -> (i128, i128) {
    match op {
        Op::Add(c) => {
            let c = c as i128;
            (l - c, r - c)
        }
        Op::SubFrom(c) => {
            let c = c as i128;
            (c - r, c - l)
        }
    }
}

/// Evaluates P(start, x) = |{ a <= x : f_{n-1}(...f_{start}(a)) == target }|
/// in a single non-branching O(n) pass using precomputed per-step delta constants
/// and O(1) bounding-box / full-density short-circuits.
#[inline(always)]
fn eval_prefix(program: &[Instr], layers: &[Layer], start: usize, mut x: i128, target: i128) -> i128 {
    let n = program.len();
    let mut acc: i128 = 0;
    let mut sign: i128 = 1;
    let mut j = start;

    while j < n {
        let layer = unsafe { *layers.get_unchecked(j) };
        if layer.total == 0 || x < layer.lo {
            return acc;
        }
        if x >= layer.hi {
            return acc + sign * layer.total;
        }
        if layer.total == layer.hi - layer.lo + 1 {
            return acc + sign * (x - layer.lo + 1);
        }

        let instr = unsafe { *program.get_unchecked(j) };
        match instr.cond {
            Cond::Always => match instr.op {
                Op::Add(c) => x += c as i128,
                Op::SubFrom(c) => {
                    acc += sign * unsafe { layers.get_unchecked(j + 1).total };
                    sign = -sign;
                    x = c as i128 - x - 1;
                }
            },
            Cond::Lt(y) => {
                if x < y as i128 {
                    match instr.op {
                        Op::Add(c) => x += c as i128,
                        Op::SubFrom(c) => {
                            acc += sign * unsafe { layers.get_unchecked(j + 1).total };
                            sign = -sign;
                            x = c as i128 - x - 1;
                        }
                    }
                } else {
                    acc += sign * layer.delta;
                }
            }
            Cond::Gt(y) => {
                if x > y as i128 {
                    acc += sign * layer.delta;
                    match instr.op {
                        Op::Add(c) => x += c as i128,
                        Op::SubFrom(c) => {
                            acc += sign * unsafe { layers.get_unchecked(j + 1).total };
                            sign = -sign;
                            x = c as i128 - x - 1;
                        }
                    }
                }
            }
        }
        j += 1;
    }

    if x >= target {
        acc + sign
    } else {
        acc
    }
}

#[inline(always)]
fn eval_prefix_op(program: &[Instr], layers: &[Layer], k1: usize, op: Op, x: i128, target: i128) -> i128 {
    match op {
        Op::Add(c) => eval_prefix(program, layers, k1, x + c as i128, target),
        Op::SubFrom(c) => {
            layers[k1].total - eval_prefix(program, layers, k1, c as i128 - x - 1, target)
        }
    }
}

fn count_preimages(program: &[Instr], target: i64) -> i128 {
    let n = program.len();
    let target128 = target as i128;
    let mut layers = vec![Layer::default(); n + 1];
    layers[n] = Layer {
        total: 1,
        delta: 0,
        lo: target128,
        hi: target128,
    };

    for k in (0..n).rev() {
        let next = layers[k + 1];
        if next.total == 0 {
            continue;
        }
        let instr = program[k];
        match instr.cond {
            Cond::Always => {
                let (lo, hi) = inv_op_bounds(instr.op, next.lo, next.hi);
                layers[k] = Layer {
                    total: next.total,
                    delta: 0,
                    lo,
                    hi,
                };
            }
            Cond::Lt(y) => {
                let y = y as i128;
                let (il, ir) = inv_op_bounds(instr.op, next.lo, next.hi);
                let b1 = if next.hi >= y {
                    Some((next.lo.max(y), next.hi))
                } else {
                    None
                };
                let b2 = if il <= y - 1 {
                    Some((il, ir.min(y - 1)))
                } else {
                    None
                };
                let Some((lo, hi)) = (match (b1, b2) {
                    (Some((l1, h1)), Some((l2, h2))) => Some((l1.min(l2), h1.max(h2))),
                    (Some(b), None) | (None, Some(b)) => Some(b),
                    (None, None) => None,
                }) else {
                    continue;
                };
                let delta = eval_prefix_op(program, &layers, k + 1, instr.op, y - 1, target128)
                    - eval_prefix(program, &layers, k + 1, y - 1, target128);
                let total = next.total + delta;
                if total > 0 {
                    layers[k] = Layer {
                        total,
                        delta,
                        lo,
                        hi,
                    };
                }
            }
            Cond::Gt(y) => {
                let y = y as i128;
                let (il, ir) = inv_op_bounds(instr.op, next.lo, next.hi);
                let b1 = if next.lo <= y {
                    Some((next.lo, next.hi.min(y)))
                } else {
                    None
                };
                let b2 = if ir >= y + 1 {
                    Some((il.max(y + 1), ir))
                } else {
                    None
                };
                let Some((lo, hi)) = (match (b1, b2) {
                    (Some((l1, h1)), Some((l2, h2))) => Some((l1.min(l2), h1.max(h2))),
                    (Some(b), None) | (None, Some(b)) => Some(b),
                    (None, None) => None,
                }) else {
                    continue;
                };
                let delta = eval_prefix(program, &layers, k + 1, y, target128)
                    - eval_prefix_op(program, &layers, k + 1, instr.op, y, target128);
                let total = next.total + delta;
                if total > 0 {
                    layers[k] = Layer {
                        total,
                        delta,
                        lo,
                        hi,
                    };
                }
            }
        }
    }

    layers[0].total
}

fn solve(input: &str) -> (i64, i128) {
    let program = parse_program(input);
    let p1 = run_program(&program, TARGET_ITEM);
    let p2 = count_preimages(&program, TARGET_ITEM);
    (p1, p2)
}

fn main() {
    let input = if let Some(path) = env::args().nth(1) {
        fs::read_to_string(&path).expect("failed to read input file")
    } else {
        let mut buf = String::new();
        io::stdin()
            .read_to_string(&mut buf)
            .expect("failed to read stdin");
        buf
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

    const EXAMPLE: &str = "\
acc = acc + 48 if acc < 460
acc = 1538 - acc
acc = 2109 - acc if acc > 1055
acc = acc + 513
acc = acc + -8 if acc > 1554
acc = 3937 - acc
acc = 4773 - acc if acc > 2385
acc = acc + 1 if acc > 2380
acc = 4765 - acc if acc < 2382
acc = acc + -1 if acc < 2384
acc = 4769 - acc if acc < 2385
acc = acc + -359
";

    #[test]
    fn test_example_both_parts() {
        assert_eq!(solve(EXAMPLE), (3545, 40));
    }

    #[test]
    fn test_basic_ops_and_conditions() {
        let prog = parse_program("acc = acc + -3\nacc = 93 - acc\n");
        assert_eq!(run_program(&prog, 11), 85);
        assert_eq!(count_preimages(&prog, 85), 1);

        let prog2 = parse_program("acc = acc + 10 if acc < 100\nacc = acc + 10 if acc < 100\n");
        assert_eq!(run_program(&prog2, 90), 100);
    }

    #[test]
    fn test_empty_preimage_and_overlapping_folds() {
        // Gap excision: acc < 100 maps to < 90, acc >= 100 stays >= 100, so 95 is unreachable.
        let prog = parse_program("acc = acc + -10 if acc < 100\n");
        assert_eq!(count_preimages(&prog, 95), 0);
        assert_eq!(count_preimages(&prog, 89), 1);
        assert_eq!(count_preimages(&prog, 100), 1);

        // Reflection fold: acc < 100 maps to > 100, so 95 is unreachable, 100 has 1, 105 has 2.
        let prog2 = parse_program("acc = 200 - acc if acc < 100\n");
        assert_eq!(count_preimages(&prog2, 95), 0);
        assert_eq!(count_preimages(&prog2, 100), 1);
        assert_eq!(count_preimages(&prog2, 105), 2);
    }

    #[test]
    fn test_example_preimages_match_bruteforce() {
        let prog = parse_program(EXAMPLE);
        let bf = (0..1000)
            .filter(|&x| run_program(&prog, x) == TARGET_ITEM)
            .count() as i128;
        assert_eq!(count_preimages(&prog, TARGET_ITEM), bf);
        assert_eq!(bf, 40);
    }
}
