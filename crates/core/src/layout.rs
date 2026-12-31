//! Where every node sits. All arrangements share one node order, so the interface can morph between any two.
use crate::graph::{Edge, Graph, Node};
use rayon::prelude::*;
use std::collections::{BTreeMap, HashMap, HashSet};
use std::f32::consts::{PI, TAU};
use std::sync::LazyLock;

pub const STYLES: [&str; 58] = [
    "brain",
    "neural",
    "orbital",
    "force",
    "tree",
    "radial",
    "clusters",
    "galaxy",
    "minimal",
    "cosmos",
    "galaxies",
    "matrix",
    "core",
    "burst",
    "ridge",
    "helix",
    "funnel",
    "bloom",
    "blocks",
    "sunburst",
    "planet",
    "nova",
    "hole",
    "pulsar",
    "orrery",
    "web",
    "comets",
    "collision",
    "signs",
    "oak",
    "dandelion",
    "jelly",
    "shell",
    "butterfly",
    "heart",
    "globe",
    "torus",
    "knot",
    "mobius",
    "infinity",
    "hourglass",
    "gem",
    "lattice",
    "hypercube",
    "urchin",
    "lissajous",
    "lorenz",
    "aizawa",
    "halvorsen",
    "magnet",
    "ripple",
    "tornado",
    "calendar",
    "spiral",
    "weave",
    "sunrise",
    "portal",
    "multiverse",
];
/// These have a drawing of their own for paper.
const CHARTS: [&str; 5] = ["calendar", "spiral", "weave", "sunrise", "portal"];
pub(crate) type P = [f32; 3];

/// 60 000 places on the folds of a brain, ordered so that any prefix covers it evenly.
static SLOTS: LazyLock<Vec<P>> = LazyLock::new(|| {
    let b = include_bytes!("../../../assets/slots.bin");
    b.as_chunks::<8>()
        .0
        .iter()
        .map(|c| {
            std::array::from_fn(|i| {
                i16::from_le_bytes([c[i * 2], c[i * 2 + 1]]) as f32 / 32767.0 * 1.5
            })
        })
        .collect()
});

fn hash(x: i64) -> u64 {
    let mut z = (x as u64).wrapping_add(0x9E3779B97F4A7C15);
    z = (z ^ (z >> 30)).wrapping_mul(0xBF58476D1CE4E5B9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94D049BB133111EB);
    z ^ (z >> 31)
}
/// Numbers from here on count the points of a form. Each further one falls into a gap the ones before it left, so
/// a hundred files already show the whole form and thousands fill it in.
pub(crate) const SEQ: i64 = 1 << 40;
/// So many files draw the outside of a form. Only the ones after them fill its inside.
pub(crate) const OUTER: f32 = 3500.0;
const PRIMES: [u16; 64] = [
    2, 3, 5, 7, 11, 13, 17, 19, 23, 29, 31, 37, 41, 43, 47, 53, 59, 61, 67, 71, 73, 79, 83, 89, 97,
    101, 103, 107, 109, 113, 127, 131, 137, 139, 149, 151, 157, 163, 167, 173, 179, 181, 191, 193,
    197, 199, 211, 223, 227, 229, 233, 239, 241, 251, 257, 263, 269, 271, 277, 281, 283, 293, 307,
    311,
];
pub(crate) fn unit(x: i64, salt: i64) -> f32 {
    if x >= SEQ {
        let step = f64::from(PRIMES[(salt & 63) as usize]).sqrt();
        return (((x - SEQ) as f64 + 0.5) * step).fract() as f32;
    }
    (hash(x.wrapping_mul(31).wrapping_add(salt)) >> 40) as f32 / (1u64 << 24) as f32
}
fn slot_pos(s: i64, id: i64) -> P {
    let n = SLOTS.len() as i64;
    let mut p = SLOTS[(s % n) as usize];
    if s >= OUTER as i64 {
        // The folds are full: from here on files fill the inside, evenly up to the middle of their part.
        let mid = if p[1] < -0.12 && p[2] < -0.05 {
            [0.0, -0.36, -0.45]
        } else {
            [0.27 * p[0].signum(), 0.10, 0.0]
        };
        let k = unit(s, 71).cbrt();
        p = std::array::from_fn(|i| mid[i] + (p[i] - mid[i]) * k);
    }
    if s < n {
        return p;
    }
    // More documents than places: share a place with a small stable offset.
    std::array::from_fn(|i| p[i] + (unit(id, i as i64) - 0.5) * 0.03)
}

/// Places from here on belong to the spine. Which vertebra it is follows from the file's top folder.
const SPINE: i64 = 1_000_000;
/// How long a full spine is. The brain itself is about 1.9 high.
const LONG: f32 = 3.3;
/// How many files a complete vertebra has.
const BONE: usize = 30;
/// How many vertebrae a full spine has.
const LEVELS: usize = 33;
/// The top folder a file belongs to: the one directly inside the vault, or the vault itself for loose files.
fn bone(g: &Graph, n: &Node) -> i64 {
    let (mut top, mut below, mut at) = (0, 0, n.folder);
    while let Some(f) = g.node(at) {
        (below, top) = (top, at);
        at = f.folder;
    }
    if below != 0 {
        below
    } else {
        top
    }
}
/// The files that make up the spine: from every top folder, the ones with the fewest connections.
fn spine(g: &Graph, files: &[usize]) -> Vec<usize> {
    let mut by: BTreeMap<i64, Vec<usize>> = BTreeMap::new();
    files
        .iter()
        .for_each(|&i| by.entry(bone(g, &g.nodes[i])).or_default().push(i));
    let mut v: Vec<Vec<usize>> = by.into_values().filter(|v| v.len() > 2).collect();
    v.sort_by_key(|v| std::cmp::Reverse(v.len()));
    v.truncate(LEVELS); // shortcut: only the 24 largest top folders are in the spine, add levels if vaults need more
    v.into_iter()
        .flat_map(|mut v| {
            v.sort_by_key(|&i| (g.nodes[i].degree, g.nodes[i].id));
            let n = (v.len() / 4).max(v.len().min(16) / 2);
            v.truncate(n);
            v
        })
        .collect()
}
/// The middle of the spine, this far below the head.
fn column(down: f32) -> P {
    [0.0, -0.64 - down, -0.275 + 0.10 * (down * 1.9).sin()]
}
/// From the body to the page (seen from the side) or into space.
fn posed(q: P, flat: bool) -> P {
    if flat {
        [-q[2] * 1.15 + q[0] * 0.10, q[1] * 1.15, 0.0]
    } else {
        q
    }
}
/// Points down the middle of the spine, from the neck on. Connections to files in the spine run along them.
pub fn cord(g: &Graph, style: &str, flat: bool) -> Vec<P> {
    if style != "brain" || !g.nodes.iter().any(|x| x.id > 0 && x.slot >= SPINE) {
        return vec![];
    }
    (0..13)
        .map(|k| {
            let q = if k == 0 {
                [0.0, -0.62, -0.2]
            } else {
                column(k as f32 / 12.0 * LONG)
            };
            posed(q, flat)
        })
        .collect()
}
/// The back around vertebra `level`: ribs, shoulder blades and flanks. As in a real body, each strip of it belongs to
/// the vertebra at its height, and so to that folder. Relative to the middle of the vertebra.
fn back(u: f32, h: f32, id: i64) -> P {
    let j = |s, r: f32| (unit(id, s) + unit(id, s + 9) - 1.0) * r;
    // Half the width of the body from the neck to the hips.
    const WIDE: [(f32, f32); 9] = [
        (0.0, 0.20),
        (0.06, 0.32),
        (0.13, 1.02),
        (0.19, 1.16),
        (0.32, 0.98),
        (0.50, 0.80),
        (0.64, 0.70),
        (0.80, 0.86),
        (1.0, 0.62),
    ];
    let wide = |u: f32| {
        let k = WIDE
            .iter()
            .rposition(|w| w.0 <= u)
            .unwrap_or(0)
            .min(WIDE.len() - 2);
        let ((a, x), (b, y)) = (WIDE[k], WIDE[k + 1]);
        let t = ((u - a) / (b - a)).clamp(0.0, 1.0);
        x + (y - x) * t * t * (3.0 - 2.0 * t)
    };
    let side = if unit(id, 30) < 0.5 { 1.0 } else { -1.0 };
    let kind = unit(id, 31);
    // The skin: a groove along the spine, a ridge of muscle on both sides of it, flanks that curve forwards.
    let skin = |s: f32, w: f32| {
        0.62 * w * s.powf(2.4) - 0.13 * (-((s - 0.20) / 0.17).powi(2)).exp() - 0.07
    };
    if (0.15..0.58).contains(&u) && kind < 0.56 {
        let a = 0.12 + 1.75 * unit(id, 32).powf(0.8);
        let w = wide(u) * 0.90;
        return [
            side * w * a.sin(),
            -0.20 * a * a + 0.05 + j(33, 0.010),
            w * 0.55 * (1.0 - a.cos()) - 0.05 + j(34, 0.012),
        ];
    }
    if (0.14..0.40).contains(&u) && kind > 0.80 {
        // The shoulder blade is a triangle that points down.
        let t = (u - 0.14) / 0.26;
        let (inner, outer) = (0.26 + 0.10 * t, 0.86 - 0.44 * t);
        let q = unit(id, 32);
        let s = if q < 0.35 {
            inner
        } else if q < 0.7 {
            outer
        } else {
            inner + (outer - inner) * unit(id, 35)
        };
        let w = wide(u);
        return [
            side * (s * w + j(33, 0.012)),
            j(36, h),
            skin(s, w) - 0.06 + j(34, 0.010),
        ];
    }
    let (s, y) = (0.06 + 0.94 * unit(id, 32).powf(0.75), j(36, h));
    let w = wide(u - y / LONG);
    [side * s * w, y, skin(s, w) + j(34, 0.012)]
}
/// Where dot `k` of a vertebra lies. `u` runs from 0 at the neck to 1 at the tail. Most dots form the column, some its
/// side processes, and the rest follow the nerves that leave it on both sides.
fn vertebra(k: usize, m: usize, level: usize, u: f32, h: f32, id: i64) -> P {
    let j = |s, r: f32| (unit(id, s) + unit(id, s + 9) - 1.0) * r;
    let t = (k as f32 * 0.618_034 + 0.31).fract();
    let w = (0.040 + 0.030 * (u * 1.25).min(1.0)) * (1.0 - 0.62 * ((u - 0.84) / 0.16).max(0.0));
    let both = m > 40; // few files: one good nerve per vertebra, alternating sides
    let side = if (if both { k / 10 } else { level }) % 2 == 0 {
        1.0
    } else {
        -1.0
    };
    let turn = if k % 2 == 0 { 1.0 } else { -1.0 };
    match k % 10 {
        0..=4 => {
            let a = k as f32 * 2.399_96;
            let rim = if k % 3 == 0 {
                j(1, h)
            } else {
                turn * h * 0.27 + j(1, 0.008)
            };
            [
                w * a.cos() + j(2, 0.008),
                rim,
                w * 0.8 * a.sin() + j(3, 0.008),
            ]
        }
        5 => [
            turn * w * (1.0 + 1.3 * t) + j(2, 0.008),
            h * 0.2 * t + j(1, 0.008),
            -w * 0.6 * t,
        ],
        6 => [
            j(2, 0.008),
            -h * 0.7 * t + j(1, 0.008),
            -w * (0.8 + 1.5 * t),
        ],
        _ => {
            // Nerves are long at the neck and the tail and short in between.
            let long = 0.20 + 0.46 * (2.0 * u - 1.0).abs().powf(1.4);
            let fork = if m > 120 {
                (k / 20 % 3) as f32 - 1.0
            } else {
                0.0
            };
            let (out, down) = (1.0 - 0.45 * u + fork * 0.13, 0.25 + 0.9 * u - fork * 0.22);
            [
                side * (w + long * out * t.powf(0.85)) + j(2, 0.007),
                -long * down * t.powf(1.7) + j(1, 0.007),
                long * 0.30 * (t * PI).sin() * (0.4 + fork * 0.3) + j(3, 0.007),
            ]
        }
    }
}

/// Gives every file a place. Existing places never change unless `rebalance` is asked for or the collection more than doubles.
pub fn assign_slots(g: &mut Graph, rebalance: bool) {
    let files: Vec<usize> = (0..g.nodes.len()).filter(|&i| g.nodes[i].id > 0).collect();
    let fresh: Vec<usize> = files
        .iter()
        .copied()
        .filter(|&i| g.nodes[i].slot < 0)
        .collect();
    let backbone = files.iter().filter(|&&i| g.nodes[i].slot >= SPINE).count();
    let no_spine = backbone == 0 && files.len() > 7;
    if files.is_empty() || fresh.is_empty() && !rebalance && !no_spine {
        return;
    }
    if rebalance || no_spine || fresh.len() * 2 > files.len() {
        let low = if files.len() > 7 {
            spine(g, &files)
        } else {
            vec![]
        };
        low.iter()
            .enumerate()
            .for_each(|(k, &i)| g.nodes[i].slot = SPINE + k as i64);
        let low: HashSet<usize> = low.into_iter().collect();
        let files: Vec<usize> = files.into_iter().filter(|i| !low.contains(i)).collect();
        // Order clusters so that related ones are neighbours, then cut the brain along that order.
        let mut between: HashMap<(i64, i64), f32> = HashMap::new();
        for e in g.edges.iter().filter(|e| e.kind != 0) {
            let (a, b) = (g.nodes[g.idx[&e.a]].cluster, g.nodes[g.idx[&e.b]].cluster);
            if a != b {
                *between.entry((a, b)).or_default() += e.w;
                *between.entry((b, a)).or_default() += e.w;
            }
        }
        let mut count: BTreeMap<i64, usize> = BTreeMap::new();
        files
            .iter()
            .for_each(|&i| *count.entry(g.nodes[i].cluster).or_default() += 1);
        let mut left: Vec<i64> = count.keys().copied().collect();
        left.sort_by_key(|c| std::cmp::Reverse(count[c]));
        let mut order: Vec<i64> = vec![];
        while !left.is_empty() {
            let i = order
                .last()
                .and_then(|l| {
                    left.iter()
                        .enumerate()
                        .map(|(i, c)| {
                            (
                                i,
                                between.get(&(*l, *c)).copied().unwrap_or(0.0)
                                    / (count[c] as f32).sqrt(),
                            )
                        })
                        .filter(|x| x.1 > 0.0)
                        .max_by(|a, b| a.1.total_cmp(&b.1))
                })
                .map(|x| x.0)
                .unwrap_or(0);
            order.push(left.remove(i));
        }
        let rank: HashMap<i64, usize> = order.iter().enumerate().map(|(i, c)| (*c, i)).collect();
        let mut list = files.clone();
        list.sort_by_key(|&i| (rank[&g.nodes[i].cluster], g.nodes[i].folder, g.nodes[i].id));
        // With more documents than places the numbers go on, and places are shared (`slot_pos`).
        // shortcut: a million documents reach the numbers of the spine, raise SPINE before a vault gets that large.
        let m = (list.len() as f32 * 1.18) as usize + 6;
        let mut slots: Vec<u32> = (0..m as u32).collect();
        let keys: Vec<i64> = list.iter().map(|&i| g.nodes[i].cluster).collect();
        let mut out = vec![0i64; list.len()];
        cut(&list, &keys, &mut slots, &mut out, 0);
        for (k, &i) in list.iter().enumerate() {
            g.nodes[i].slot = out[k];
        }
        return;
    }
    let mut used: HashSet<i64> = files
        .iter()
        .map(|&i| g.nodes[i].slot)
        .filter(|s| *s >= 0)
        .collect();
    let mut near: HashMap<i64, Vec<i64>> = HashMap::new();
    let set: HashSet<i64> = fresh.iter().map(|&i| g.nodes[i].id).collect();
    for e in g.edges.iter().filter(|e| e.a > 0 && e.b > 0) {
        for (x, y) in [(e.a, e.b), (e.b, e.a)] {
            if set.contains(&x) {
                near.entry(x).or_default().push(y);
            }
        }
    }
    let mut mid: HashMap<i64, (P, f32)> = HashMap::new();
    for &i in &files {
        let n = &g.nodes[i];
        if (0..SPINE).contains(&n.slot) {
            let p = slot_pos(n.slot, n.id);
            let e = mid.entry(n.cluster).or_insert(([0.0; 3], 0.0));
            (0..3).for_each(|k| e.0[k] += p[k]);
            e.1 += 1.0;
        }
    }
    let bones: HashSet<i64> = files
        .iter()
        .map(|&i| &g.nodes[i])
        .filter(|n| n.slot >= SPINE)
        .map(|n| bone(g, n))
        .collect();
    let mut next = files
        .iter()
        .map(|&i| g.nodes[i].slot + 1)
        .max()
        .unwrap_or(0)
        .max(SPINE);
    // New files stay among the places in use, so the folds fill up before the inside does.
    let open = used
        .iter()
        .filter(|s| **s < SPINE)
        .max()
        .map_or(0, |s| s + 1);
    let open = (open as usize)
        .max(files.len() * 118 / 100 + 6)
        .min(SLOTS.len());
    let mut taken = used
        .iter()
        .filter(|s| (0..open as i64).contains(s))
        .count();
    for (k, i) in fresh.into_iter().enumerate() {
        let id = g.nodes[i].id;
        // A new file without connections joins its vertebra, as long as the spine stays the smaller part.
        if !near.contains_key(&id)
            && (backbone + k) * 4 < files.len()
            && bones.contains(&bone(g, &g.nodes[i]))
        {
            g.nodes[i].slot = next;
            next += 1;
            continue;
        }
        let around: Vec<P> = near
            .get(&id)
            .into_iter()
            .flatten()
            .filter_map(|j| g.node(*j))
            .filter(|n| (0..SPINE).contains(&n.slot))
            .take(12)
            .map(|n| slot_pos(n.slot, n.id))
            .collect();
        let want = if !around.is_empty() {
            std::array::from_fn(|k| around.iter().map(|p| p[k]).sum::<f32>() / around.len() as f32)
        } else if let Some((s, n)) = mid
            .get(&g.nodes[i].cluster)
            .filter(|_| g.nodes[i].cluster > 0)
        {
            std::array::from_fn(|k| s[k] / n)
        } else {
            SLOTS[hash(id) as usize % open.min(4000)]
        };
        let d = |p: &P| (0..3).map(|k| (p[k] - want[k]).powi(2)).sum::<f32>();
        // Once every place is taken there is nothing to look for.
        let best = (taken < open)
            .then(|| {
                SLOTS
                    .iter()
                    .take(open)
                    .enumerate()
                    .filter(|(s, _)| !used.contains(&(*s as i64)))
                    .min_by(|a, b| d(a.1).total_cmp(&d(b.1)))
                    .map(|x| x.0 as i64)
            })
            .flatten();
        taken += best.is_some() as usize;
        let s = best.unwrap_or_else(|| SLOTS.len() as i64 + (hash(id) % SLOTS.len() as u64) as i64);
        used.insert(s);
        g.nodes[i].slot = s;
    }
}

/// Splits documents and places in half together until each document has its own place. The warp keeps borders organic.
fn cut(list: &[usize], keys: &[i64], slots: &mut [u32], out: &mut [i64], depth: u32) {
    if list.is_empty() {
        return;
    }
    if list.len() == 1 {
        out[0] = *slots.iter().min().unwrap() as i64;
        return;
    }
    let mid = list.len() / 2;
    // Prefer to cut between clusters when a border is reasonably central.
    let at = (list.len() / 5 + 1..list.len() * 4 / 5)
        .filter(|&i| keys[i] != keys[i - 1])
        .min_by_key(|&i| i.abs_diff(mid))
        .unwrap_or(mid)
        .max(1);
    let place = |s: u32| SLOTS[s as usize % SLOTS.len()];
    let warp = |s: u32| -> P {
        let p = place(s);
        let w = |a: f32, b: f32| {
            0.09 * ((a * 6.1 + depth as f32).sin() + (b * 7.7 - depth as f32 * 1.7).cos())
                + 0.04 * (a * 17.0 + b * 13.0).sin()
        };
        [
            p[0] + w(p[1], p[2]),
            p[1] + w(p[2], p[0]),
            p[2] + w(p[0], p[1]),
        ]
    };
    let (mut lo, mut hi) = ([f32::MAX; 3], [f32::MIN; 3]);
    for s in slots.iter() {
        let p = place(*s);
        for k in 0..3 {
            lo[k] = lo[k].min(p[k]);
            hi[k] = hi[k].max(p[k]);
        }
    }
    let axis = (0..3)
        .max_by(|&a, &b| (hi[a] - lo[a]).total_cmp(&(hi[b] - lo[b])))
        .unwrap();
    let k = (slots.len() * at / list.len()).clamp(at, slots.len() - (list.len() - at));
    slots.select_nth_unstable_by(k, |a, b| warp(*a)[axis].total_cmp(&warp(*b)[axis]));
    let (s1, s2) = slots.split_at_mut(k);
    let (o1, o2) = out.split_at_mut(at);
    cut(&list[..at], &keys[..at], s1, o1, depth + 1);
    cut(&list[at..], &keys[at..], s2, o2, depth + 1);
}

fn ball(i: usize, n: usize, r: f32, flat: bool) -> P {
    let g = PI * (3.0 - 5f32.sqrt());
    let t = (i as f32 + 0.5) / n.max(1) as f32;
    let a = i as f32 * g;
    if flat {
        let q = r * t.sqrt();
        return [q * a.cos(), q * a.sin(), 0.0];
    }
    let y = 1.0 - 2.0 * unit(SEQ + i as i64, 0);
    let s = (1.0 - y * y).sqrt();
    let q = r * t.cbrt();
    [q * s * a.cos(), q * y, q * s * a.sin()]
}

/// Members of each cluster, biggest cluster first, each ordered by how connected it is.
fn groups(g: &Graph) -> Vec<Vec<usize>> {
    let mut m: BTreeMap<i64, Vec<usize>> = BTreeMap::new();
    for (i, n) in g.nodes.iter().enumerate() {
        m.entry(n.cluster).or_default().push(i);
    }
    let mut v: Vec<Vec<usize>> = m.into_values().collect();
    v.iter_mut()
        .for_each(|x| x.sort_by_key(|&i| (std::cmp::Reverse(g.nodes[i].degree), g.nodes[i].id)));
    v.sort_by_key(|x| std::cmp::Reverse(x.len()));
    v
}

/// How much room each group needs, as a share of everything.
fn radii(gs: &[Vec<usize>], n: usize, flat: bool) -> Vec<f32> {
    gs.iter()
        .map(|v| {
            0.05 + if flat {
                0.95 * (v.len() as f32 / n as f32).sqrt()
            } else {
                0.75 * (v.len() as f32 / n as f32).cbrt()
            }
        })
        .collect()
}
/// Closest free spot on a growing spiral for each radius, so big groups sit in the middle without overlap.
fn spots(rad: &[f32], gap: f32, flat: bool) -> Vec<P> {
    let mut at: Vec<P> = vec![];
    for (c, r) in rad.iter().enumerate() {
        let free = |q: &P| {
            at.iter().zip(rad).all(|(o, ro)| {
                (0..3).map(|i| (o[i] - q[i]).powi(2)).sum::<f32>().sqrt() > (ro + r) * gap
            })
        };
        at.push(
            (0..6000)
                .map(|k| ball(k, 6000, 3.4, flat))
                .find(free)
                .unwrap_or(ball(c, rad.len(), 3.6, flat)),
        );
    }
    at
}

/// Shares a rectangle out in proportion to the weights, by halving it across its longer side.
fn share(w: &[f32], [x, y, a, b]: [f32; 4], out: &mut Vec<[f32; 4]>) {
    if w.len() < 2 {
        return out.extend(w.iter().map(|_| [x, y, a, b]));
    }
    let all: f32 = w.iter().sum();
    let (mut k, mut s) = (1, w[0]);
    while k < w.len() - 1 && s + w[k] / 2.0 < all / 2.0 {
        s += w[k];
        k += 1;
    }
    let f = s / all;
    if a >= b {
        share(&w[..k], [x, y, a * f, b], out);
        share(&w[k..], [x + a * f, y, a * (1.0 - f), b], out);
    } else {
        share(&w[..k], [x, y, a, b * f], out);
        share(&w[k..], [x, y + b * f, a, b * (1.0 - f)], out);
    }
}
/// Every top folder with the folders below it that hold documents.
fn shelves(g: &Graph) -> Vec<(i64, Vec<Vec<usize>>)> {
    let mut m: BTreeMap<i64, BTreeMap<i64, Vec<usize>>> = BTreeMap::new();
    for (i, x) in g.nodes.iter().enumerate().filter(|(_, x)| x.id > 0) {
        m.entry(bone(g, x))
            .or_default()
            .entry(x.folder)
            .or_default()
            .push(i);
    }
    let mut v: Vec<(i64, Vec<Vec<usize>>)> = m
        .into_iter()
        .map(|(k, x)| (k, x.into_values().collect()))
        .collect();
    v.iter_mut()
        .for_each(|x| x.1.sort_by_key(|l| std::cmp::Reverse(l.len())));
    v.sort_by_key(|(_, x)| std::cmp::Reverse(x.iter().map(|l| l.len()).sum::<usize>()));
    v
}
/// Where a file is in a form. The number picks one point of it, and the last value says whether that point is on the
/// outline of the form or anywhere in it.
pub(crate) type Form<'a> = Box<dyn Fn(usize, i64, bool) -> P + 'a>;
/// The fine lines of a form: each two points are one line, in the colour of the file whose index they carry. What the
/// number has behind the point says how far the line has faded there, from 0 to 0.45.
pub(crate) type Lines = Vec<(P, f32)>;
pub(crate) fn line(out: &mut Lines, i: usize, a: P, b: P) {
    out.extend([(a, i as f32), (b, i as f32)]);
}
/// The light a file leaves behind: a line through these points that fades towards the last one.
pub(crate) fn trace(out: &mut Lines, i: usize, p: &[P]) {
    let at = |k: usize| (p[k], i as f32 + 0.45 * k as f32 / (p.len() - 1) as f32);
    (1..p.len()).for_each(|k| out.extend([at(k - 1), at(k)]));
}
fn form<'a>(
    g: &'a Graph,
    style: &str,
    flat: bool,
    folds: f32,
    lines: &mut Lines,
) -> Option<Box<dyn Fn(usize) -> P + 'a>> {
    // The outline comes first: the best connected files of every subject draw it, the others lie inside.
    let chart = CHARTS.contains(&style) || matches!(style, "blocks" | "sunburst");
    let mut key = vec![(0i64, false); g.nodes.len()];
    let files = g.nodes.iter().filter(|x| x.id > 0).count() as f32;
    let mut gs = groups(g);
    gs.iter_mut().for_each(|v| v.retain(|&i| g.nodes[i].id > 0));
    for (c, v) in gs.iter().enumerate() {
        for (k, &i) in v.iter().enumerate() {
            key[i] = if chart {
                (g.nodes[i].id, false)
            } else {
                (
                    SEQ + (k + c * 10_007) as i64,
                    (k as f32 + 0.5) / v.len() as f32 * files < OUTER,
                )
            };
        }
    }
    let f = points(g, style, flat, folds, lines)?;
    Some(Box::new(move |i| f(i, key[i].0, key[i].1)))
}
fn points<'a>(
    g: &'a Graph,
    style: &str,
    flat: bool,
    folds: f32,
    lines: &mut Lines,
) -> Option<Form<'a>> {
    if !STYLES[14..].contains(&style) {
        return None;
    }
    let n = g.nodes.len();
    let mut gs = groups(g);
    gs.iter_mut().for_each(|v| v.retain(|&i| g.nodes[i].id > 0));
    gs.retain(|v| !v.is_empty());
    // When each document last changed, from the oldest (0) to the newest (1).
    let mut by: Vec<usize> = gs.iter().flatten().copied().collect();
    by.sort_by_key(|&i| (g.nodes[i].modified, g.nodes[i].id));
    let (all, m) = (by.len().max(1) as f32, gs.len().max(1));
    let mut age = vec![0f32; n];
    by.iter()
        .enumerate()
        .for_each(|(k, &i)| age[i] = (k as f32 + 0.5) / all);
    if STYLES[22..].contains(&style) {
        let f = crate::shapes::form(g, gs, age, style, flat, folds, lines)?;
        // On paper every shape is seen from a little above.
        return Some(if flat && !CHARTS.contains(&style) {
            Box::new(move |i, id, speck| {
                let p = f(i, id, speck);
                [p[0], p[1] * 0.87 - p[2] * 0.49, 0.0]
            })
        } else {
            f
        });
    }
    let nz = |id, s| (unit(id, s) + unit(id, s + 9) + unit(id, s + 18)) / 1.5 - 1.0;
    let mut row = vec![0usize; n];
    gs.iter()
        .enumerate()
        .for_each(|(c, v)| v.iter().for_each(|&i| row[i] = c));
    Some(match style {
        // A mountain range for every subject: time runs to the right, and it rises where much was changed.
        "ridge" => {
            let (old, new) = (
                g.nodes[by.first().copied()?].modified,
                g.nodes[by.last().copied()?].modified,
            );
            // Half real time and half order, so one busy day does not flatten everything else.
            for &i in &by {
                age[i] = 0.5 * age[i]
                    + 0.5 * (g.nodes[i].modified - old) as f32 / (new - old).max(1) as f32;
            }
            const BINS: usize = 128;
            let mut high = vec![[0f32; BINS]; m];
            for &i in &by {
                for (b, h) in high[row[i]].iter_mut().enumerate() {
                    *h += (-((b as f32 / (BINS - 1) as f32 - age[i]) / 0.022).powi(2)).exp();
                }
            }
            for h in &mut high {
                let top = h.iter().cloned().fold(1e-3, f32::max);
                h.iter_mut().for_each(|x| *x /= top);
            }
            let share: Vec<f32> = gs
                .iter()
                .map(|v| 0.24 + 0.55 * (v.len() as f32 / gs[0].len() as f32).sqrt())
                .collect();
            let step = (2.5 / m as f32).min(0.34);
            let put = move |c: usize, t: f32, y: f32| {
                let (x, z) = ((t - 0.5) * 3.4, (c as f32 - (m - 1) as f32 / 2.0) * step);
                if flat {
                    [x, y * 0.8 - z, 0.0]
                } else {
                    [x, y - 0.35, z]
                }
            };
            for (c, h) in high.iter().enumerate() {
                for b in 0..BINS - 1 {
                    let at = |b: usize| put(c, b as f32 / (BINS - 1) as f32, h[b] * share[c]);
                    line(lines, gs[c][0], at(b), at(b + 1));
                }
            }
            Box::new(move |i, id, speck| {
                let (c, t) = (row[i], age[i]);
                let b = t * (BINS - 1) as f32;
                let (a, f) = ((b as usize).min(BINS - 2), b.fract());
                let top = (high[c][a] * (1.0 - f) + high[c][a + 1] * f) * share[c];
                // The ridge itself first, then the slope below it.
                let y = if speck && unit(id, 2) < 0.45 {
                    1.0
                } else {
                    unit(id, 4).sqrt()
                };
                put(c, t, top * y)
            })
        }
        // Two strands wound around each other from the oldest document to the newest, joined by rungs.
        "helix" => {
            let rungs = (all.sqrt() * 1.4).clamp(12.0, 72.0);
            Box::new(move |i, id, speck| {
                let (k, mut t) = (unit(id, 2), age[i]);
                let half = if (age[i] * all) as usize % 2 == 0 {
                    0.0
                } else {
                    PI
                };
                let mut r = 0.56;
                if speck && k < 0.34 {
                    t = (t * rungs).round() / rungs;
                    r *= 1.0 - unit(id, 3);
                }
                let (a, thin) = (
                    t * TAU * 3.4 * folds + half,
                    if speck && k < 0.34 { 0.005 } else { 0.035 },
                );
                let q = [
                    (t - 0.5) * 3.9,
                    r * a.cos() + nz(id, 5) * thin,
                    r * a.sin() + nz(id, 6) * thin,
                ];
                if flat {
                    [q[0], q[1], 0.0]
                } else {
                    q
                }
            })
        }
        // Two mouths joined by a throat: the newest documents lie on the upper rim, the oldest on the lower one, and
        // what lies between them in time is on its way through. Each subject is a sector.
        "funnel" => {
            let want: Vec<f32> = gs
                .iter()
                .map(|v| 0.1 + (v.len() as f32 / all).sqrt())
                .collect();
            let sum: f32 = want.iter().sum();
            let from: Vec<f32> = (0..m)
                .map(|c| want[..c].iter().sum::<f32>() / sum * TAU)
                .collect();
            const FAR: f32 = 1.85;
            const NARROW: f32 = 0.27;
            let rings = (all.sqrt() * 0.32).clamp(3.0, 13.0).round();
            let spokes = (all.sqrt() * 1.6).clamp(14.0, 64.0).round();
            // How far along the tunnel and at which angle. The mouths are wider than the throat, so more files lie there.
            let spot = move |i: usize, id: i64, speck: bool| {
                let (c, q) = (row[i], 2.0 * age[i] - 1.0);
                let mut l = q.signum() * q.abs().powf(0.56);
                let mut a = from[c] + (0.02 + 0.96 * unit(id, 3)) * want[c] / sum * TAU;
                if speck && unit(id, 2) < 0.6 {
                    l = (l * rings).round() / rings;
                } else if speck {
                    a = (a / TAU * spokes).round() / spokes * TAU;
                }
                (l, a)
            };
            let put = move |l: f32, a: f32, near: f32| -> P {
                let a = a + 2.1 * l.signum() * (1.0 - l.abs()).powi(2);
                let l = l * FAR;
                let r = (l * l + NARROW * NARROW).sqrt() * near;
                let y = 1.85 * NARROW * (l / NARROW).asinh();
                if flat {
                    [r * a.cos(), y * 0.95 - r * a.sin() * 0.34, 0.0]
                } else {
                    [r * a.cos(), y, r * a.sin()]
                }
            };
            // The light of the files is drawn towards the throat.
            let on: Vec<(usize, i64)> = gs
                .iter()
                .enumerate()
                .flat_map(|(c, v)| {
                    v.iter()
                        .enumerate()
                        .map(move |(k, &i)| (i, SEQ + (k + c * 10_007) as i64))
                })
                .collect();
            for &(i, id) in on.iter().step_by(on.len().div_ceil(420).max(1)) {
                let (l, a) = spot(i, id, true);
                let p: Vec<P> = (0..=9)
                    .map(|k| put(l * (1.0 - 0.055 * k as f32), a, 1.0))
                    .collect();
                trace(lines, i, &p);
            }
            Box::new(move |i, id, speck| {
                let (l, a) = spot(i, id, speck);
                put(l, a, if speck { 1.0 } else { 0.94 + 0.05 * nz(id, 5) })
            })
        }
        // Folders as blocks, as large as what they hold. In 3D they are towers: the higher, the more recently changed.
        "blocks" => {
            let tops = shelves(g);
            let size = |l: &[Vec<usize>]| l.iter().map(|x| x.len()).sum::<usize>() as f32;
            let mut plots = vec![];
            let (a, b) = if flat { (3.5, 2.2) } else { (2.7, 2.7) };
            share(
                &tops.iter().map(|t| size(&t.1)).collect::<Vec<_>>(),
                [-a / 2.0, -b / 2.0, a, b],
                &mut plots,
            );
            let put = move |x: f32, up: f32, z: f32| {
                if flat {
                    [x, -z, 0.0]
                } else {
                    [x, up - 0.6, z]
                }
            };
            let mut at = vec![[0f32; 3]; n];
            for ((_, list), [x, y, a, b]) in tops.iter().zip(plots) {
                let (gap, mut inner) = (0.05f32.min(a * 0.12).min(b * 0.12), vec![]);
                share(
                    &list.iter().map(|l| l.len() as f32).collect::<Vec<_>>(),
                    [x + gap, y + gap, a - 2.0 * gap, b - 2.0 * gap],
                    &mut inner,
                );
                for (l, [x, y, a, b]) in list.iter().zip(inner) {
                    let gap = 0.014f32.min(a * 0.1).min(b * 0.1);
                    let r = [x + gap, y + gap, a - 2.0 * gap, b - 2.0 * gap];
                    let new = l.iter().map(|&i| age[i]).sum::<f32>() / l.len() as f32;
                    // The files fill the tower floor by floor from the roof down, all equally far apart.
                    let (w, d) = (r[2], r[3]);
                    let high = if flat {
                        0.0
                    } else {
                        (0.10 + 1.5 * new * new).min(3.5 * (w * d).sqrt())
                    }; // no tall towers for a handful of files
                    let mut s = (w * d / l.len() as f32).sqrt();
                    if !flat {
                        s = s.min(w.min(d)).max((w * d * high / l.len() as f32).cbrt());
                    }
                    let cols = ((w / s).round() as usize).max(1);
                    let rows = if flat {
                        l.len().div_ceil(cols)
                    } else {
                        ((d / s).round() as usize).max(1)
                    };
                    let floors = l.len().div_ceil(cols * rows);
                    let part = |k: usize, of: usize| (k as f32 + 0.5) / of as f32;
                    for (k, &i) in l.iter().enumerate() {
                        at[i] = put(
                            r[0] + w * part(k % cols, cols),
                            high * (1.0 - (k / (cols * rows)) as f32 / floors as f32),
                            r[1] + d * part(k / cols % rows, rows),
                        );
                    }
                    let corner = |k: usize, up: f32| {
                        put(
                            r[0] + if k % 4 == 1 || k % 4 == 2 { w } else { 0.0 },
                            up,
                            r[1] + if k % 4 > 1 { d } else { 0.0 },
                        )
                    };
                    for k in 0..4 {
                        line(lines, l[0], corner(k, high), corner(k + 1, high));
                        if !flat {
                            line(lines, l[0], corner(k, 0.0), corner(k + 1, 0.0));
                            line(lines, l[0], corner(k, 0.0), corner(k, high));
                        }
                    }
                }
            }
            Box::new(move |i, _, _| at[i])
        }
        // Rings are levels of folders, and every ray outside them is a document, as long as it is well connected.
        "sunburst" => {
            let most = g
                .nodes
                .iter()
                .filter(|x| x.id > 0)
                .map(|x| x.degree)
                .max()
                .unwrap_or(1)
                .max(1) as f32;
            let tops = shelves(g);
            let gap = 0.035f32.min(1.5 / tops.len().max(1) as f32);
            let turn = TAU - gap * tops.len() as f32;
            let put = move |r: f32, a: f32| {
                if flat {
                    [r * a.cos(), r * a.sin(), 0.0]
                } else {
                    [r * a.cos(), 0.42 * (r - 0.92).max(0.0), r * a.sin()]
                }
            };
            // A piece of a ring, drawn as closely set lines.
            let arc = |lines: &mut Lines, i: usize, r: [f32; 2], from: f32, wide: f32| {
                let steps = (wide * 36.0).ceil().max(2.0) as usize;
                let at = |k: usize| from + wide * k as f32 / steps as f32;
                for q in 0..=5 {
                    let r = r[0] + (r[1] - r[0]) * q as f32 / 5.0;
                    (0..steps).for_each(|k| line(lines, i, put(r, at(k)), put(r, at(k + 1))));
                }
                for a in [from, from + wide] {
                    line(lines, i, put(r[0], a), put(r[1], a));
                }
            };
            let mut at = vec![[0f32; 3]; n];
            let mut a = 0.0;
            for (_, list) in &tops {
                let from = a;
                let wide = list.iter().map(|l| l.len()).sum::<usize>() as f32 / all * turn;
                for l in list {
                    let w = l.len() as f32 / all * turn;
                    let mut l = l.clone();
                    l.sort_by_key(|&i| (std::cmp::Reverse(g.nodes[i].degree), g.nodes[i].id));
                    let half = l.len().div_ceil(2);
                    for (k, &i) in l.iter().enumerate() {
                        // The longest ray stands in the middle of its folder and the others fall away on both sides.
                        let s = if k % 2 == 0 {
                            half - 1 - k / 2
                        } else {
                            half + k / 2
                        };
                        let a = a + w * (0.03 + 0.94 * (s as f32 + 0.5) / l.len() as f32);
                        let long = 0.98 + 0.76 * (g.nodes[i].degree as f32 / most).sqrt();
                        at[i] = put(long, a);
                        line(lines, i, put(0.92, a), at[i]);
                    }
                    arc(lines, l[0], [0.66, 0.88], a + w * 0.03, w * 0.94);
                    a += w;
                }
                arc(lines, list[0][0], [0.40, 0.62], from, wide);
                a = from + wide + gap;
            }
            Box::new(move |i, _, _| at[i])
        }
        // The best connected third is the planet, the rest circles it: one band of rings for every subject.
        "planet" => {
            let mut spot = vec![(false, 0f32, 0f32, 0f32); n];
            let groove = (0.45 / all.sqrt()).max(0.0125);
            let core: usize = gs.iter().map(|v| v.len().div_ceil(3)).sum();
            let rest = (by.len() - core).max(1) as f32;
            let (mut k, mut r) = (0, 0.98);
            for v in &gs {
                let cut = v.len().div_ceil(3);
                for &i in &v[..cut] {
                    spot[i] = (
                        true,
                        1.0 - 2.0 * (k as f32 + 0.5) / core as f32,
                        k as f32 * 2.399_96,
                        0.0,
                    );
                    k += 1;
                }
                let wide = 0.80 * (v.len() - cut) as f32 / rest;
                for &i in &v[cut..] {
                    spot[i] = (false, r, 0.0, wide);
                }
                r += wide;
            }
            Box::new(move |i, id, speck| {
                let (ball, mut u, mut a, wide) = spot[i];
                if !ball {
                    // Fine grooves, so the bands look like rings and not like fog.
                    u = ((u + wide * 0.86 * unit(id, 3)) / groove).round() * groove;
                    a = unit(id, 4) * TAU;
                }
                let [x, y, z] = if ball {
                    // The planet is a shell first and solid later.
                    let r = 0.64 * if speck { 1.0 } else { unit(id, 5).cbrt() };
                    let q = (1.0 - u * u).sqrt() * r;
                    [q * a.cos(), u * r, q * a.sin()]
                } else {
                    [u * a.cos(), nz(id, 5) * 0.004, u * a.sin()]
                };
                if flat {
                    [x, z, 0.0]
                } else {
                    [x, y * 0.92 - z * 0.39, y * 0.39 + z * 0.92]
                }
            })
        }
        // An exploded star: the best connected document is what is left of it, and the oldest have flown the farthest.
        "nova" => {
            let sun = (0..n)
                .filter(|&i| g.nodes[i].id > 0)
                .max_by_key(|&i| (g.nodes[i].degree, -g.nodes[i].id));
            Box::new(move |i, id, speck| {
                if Some(i) == sun {
                    return [0.0; 3];
                }
                let c = row[i] as f32;
                let (y, a) = (1.0 - 2.0 * ((c * 0.618_034 + 0.5).fract()), c * 2.399_96);
                let q = (1.0 - y * y).sqrt();
                let lean = [q * a.cos(), y, q * a.sin()];
                let mut d: P =
                    std::array::from_fn(|j| lean[j] * 0.45 + nz(id, 11 + j as i64 * 2) * 1.5);
                if flat {
                    d[2] = 0.0;
                }
                let l = d.iter().map(|x| x * x).sum::<f32>().sqrt().max(1e-4);
                d = d.map(|x| x / l);
                // Folds in the shell: some directions were thrown farther than others.
                let fold = (d[0] * 7.0 + d[1] * 3.0).sin() * (d[1] * 6.0 - d[2] * 5.0).cos();
                let far = (0.42 + 0.86 * (1.0 - age[i]).powf(0.7)) * (1.0 + 0.22 * fold);
                let k = unit(id, 2);
                if speck && k < 0.16 {
                    // The shock wave: two thin rings around the explosion.
                    let a = d[2].atan2(d[0]) + nz(id, 3) * 1.2;
                    let r = if k < 0.10 { 1.62 } else { 1.74 } + nz(id, 4) * 0.012;
                    return if flat {
                        [r * a.cos(), r * a.sin(), 0.0]
                    } else {
                        [r * a.cos(), r * a.sin() * 0.28, r * a.sin() * 0.96]
                    };
                }
                let r = if speck {
                    far
                } else {
                    far * (1.0 - 0.72 * unit(id, 3).powi(2))
                };
                let soft = 0.01 + 0.02 * r;
                std::array::from_fn(|j| {
                    if flat && j == 2 {
                        0.0
                    } else {
                        d[j] * r + nz(id, 5 + j as i64 * 2) * soft
                    }
                })
            })
        }
        // A flower: every subject has its petals, and its best connected documents sit nearest the heart.
        _ => {
            let many: Vec<usize> = gs
                .iter()
                .map(|v| ((v.len() as f32 / all * 26.0).round() as usize).clamp(1, 7))
                .collect();
            let total: usize = many.iter().sum();
            // Petals of one subject are spread around the flower.
            let mut order: Vec<(f32, usize, usize)> = many
                .iter()
                .enumerate()
                .flat_map(|(c, &q)| (0..q).map(move |j| ((j as f32 + 0.5) / q as f32, c, j)))
                .collect();
            order.sort_by(|a, b| a.0.total_cmp(&b.0).then(a.1.cmp(&b.1)));
            let mut at: Vec<Vec<usize>> = many.iter().map(|&q| vec![0; q]).collect();
            order
                .iter()
                .enumerate()
                .for_each(|(k, &(_, c, j))| at[c][j] = k);
            let mut rank = vec![0f32; n];
            let mut leaf = vec![0usize; n];
            for (c, v) in gs.iter().enumerate() {
                for (j, &i) in v.iter().enumerate() {
                    leaf[i] = at[c][j % many[c]];
                    rank[i] = (j as f32 + 0.5) / v.len() as f32;
                }
            }
            Box::new(move |i, id, speck| {
                let (o, k) = ((leaf[i] as f32 + 0.5) / total as f32, unit(id, 2));
                let (t, v) = match speck {
                    true if k < 0.42 => (
                        unit(id, 3),
                        if unit(id, 4) < 0.5 { 1.0 } else { -1.0 } + nz(id, 5) * 0.02,
                    ),
                    true if k < 0.62 => (unit(id, 3), ((unit(id, 4) * 5.0).floor() - 2.0) * 0.32), // veins
                    true => (unit(id, 3).sqrt(), unit(id, 4) * 2.0 - 1.0),
                    false => (0.12 + 0.86 * rank[i].sqrt(), nz(id, 4) * 0.8),
                };
                let (long, rise) = (0.50 + 1.05 * o, (1.0 - o) * 1.12 + 0.12);
                let side = v * (0.13 + 0.26 * o) * (t.powf(0.75) * PI).sin().max(0.0).powf(0.8);
                let (r, a) = (long * t * rise.cos() + 0.03, leaf[i] as f32 * 2.399_96);
                let y = long * t * rise.sin() + 0.20 * v * v * t * (1.0 - t) * 2.0
                    - 0.30 * o * t * t * t
                    - 0.35;
                let (x, z) = (r * a.cos() - side * a.sin(), r * a.sin() + side * a.cos());
                if flat {
                    [x, z, 0.0]
                } else {
                    [x, y, z]
                }
            })
        }
    })
}

/// `folds` is how often a shape turns or repeats, for the shapes that have such a number. 1 is as designed.
/// Shapes for the universes of a multiverse, the largest subject first.
const WORLDS: [&str; 20] = [
    "galaxy",
    "torus",
    "heart",
    "jelly",
    "globe",
    "knot",
    "hole",
    "gem",
    "pulsar",
    "shell",
    "infinity",
    "planet",
    "hourglass",
    "butterfly",
    "nova",
    "hypercube",
    "mobius",
    "urchin",
    "helix",
    "tornado",
];
/// Every subject as a universe of its own, all in the shape `of`, or each in another one when `of` is empty.
fn worlds(g: &Graph, of: &str, flat: bool, folds: f32, lines: &mut Lines) -> Vec<P> {
    let mut p = vec![[0f32; 3]; g.nodes.len()];
    let mut gs: Vec<Vec<usize>> = groups(g)
        .into_iter()
        .map(|v| {
            v.into_iter()
                .filter(|&i| g.nodes[i].id > 0)
                .collect::<Vec<_>>()
        })
        .filter(|v| !v.is_empty())
        .collect();
    // shortcut: from the 24th subject on they share one universe, more when someone can still tell that many apart
    if gs.len() > 24 {
        let rest = gs.split_off(23).concat();
        gs.push(rest);
    }
    if gs.is_empty() {
        return p;
    }
    let most = gs.iter().map(|v| v.len()).max().unwrap_or(1) as f32;
    let r: Vec<f32> = gs
        .iter()
        .map(|v| 0.17 + 0.46 * (v.len() as f32 / most).powf(0.45))
        .collect();
    // Start on a spiral, then push apart what overlaps and pull everything together.
    let mut c: Vec<P> = (0..gs.len())
        .map(|k| {
            let (a, d) = (k as f32 * 2.399_96, 0.5 * (k as f32).sqrt());
            [
                d * a.cos(),
                if flat {
                    d * a.sin()
                } else {
                    0.5 * crate::shapes::nz(k as i64, 3)
                },
                if flat { 0.0 } else { d * a.sin() },
            ]
        })
        .collect();
    for _ in 0..300 {
        for i in 0..c.len() {
            for j in 0..i {
                let d: P = std::array::from_fn(|k| c[i][k] - c[j][k]);
                let l = d.iter().map(|x| x * x).sum::<f32>().sqrt().max(1e-3);
                let over = (r[i] + r[j]) * 1.3 - l;
                if over > 0.0 {
                    let share = r[j] / (r[i] + r[j]);
                    for k in 0..3 {
                        c[i][k] += d[k] / l * over * share * 0.6;
                        c[j][k] -= d[k] / l * over * (1.0 - share) * 0.6;
                    }
                }
            }
        }
        c.iter_mut().for_each(|q| {
            *q = [
                q[0] * 0.985,
                q[1] * if flat { 0.98 } else { 0.9 },
                q[2] * 0.985,
            ]
        });
    }
    for (n, v) in gs.iter().enumerate() {
        let of = if of.is_empty() {
            WORLDS[n % WORLDS.len()]
        } else {
            of
        };
        let here: HashSet<i64> = v.iter().map(|&i| g.nodes[i].id).collect();
        let nodes: Vec<Node> = v
            .iter()
            .enumerate()
            .map(|(k, &i)| Node {
                // Five parts, so shapes that are built from subjects have something to show.
                cluster: 1 + (k * 5 / v.len()) as i64,
                folder: 0,
                ..g.nodes[i].clone()
            })
            .collect();
        let mut sub = Graph {
            idx: nodes.iter().enumerate().map(|(k, x)| (x.id, k)).collect(),
            nodes,
            edges: g
                .edges
                .iter()
                .filter(|e| here.contains(&e.a) && here.contains(&e.b))
                .cloned()
                .collect(),
            ..Default::default()
        };
        if of == "brain" {
            assign_slots(&mut sub, true);
        }
        let own = compute(&sub, of, flat, folds);
        let mid: P =
            std::array::from_fn(|k| own.iter().map(|q| q[k]).sum::<f32>() / own.len() as f32);
        let mut far: Vec<f32> = own
            .iter()
            .map(|q| (0..3).map(|k| (q[k] - mid[k]).powi(2)).sum::<f32>().sqrt())
            .collect();
        far.sort_by(f32::total_cmp);
        let s = r[n] * 0.86 / far[(far.len() - 1) * 97 / 100].max(0.05);
        let high = own
            .iter()
            .map(|q| (q[1] - mid[1]).abs())
            .fold(0f32, f32::max);
        let lean = if !flat && high * s < 0.35 * r[n] {
            0.5
        } else {
            0.0
        }; // a disc seen from the side is only a line
        let put = |q: &P| -> P {
            let q = crate::shapes::turn(std::array::from_fn(|k| q[k] - mid[k]), lean, 1, 2);
            std::array::from_fn(|k| c[n][k] + (q[k] * s).clamp(-r[n], r[n]))
        };
        v.iter().zip(&own).for_each(|(&i, q)| p[i] = put(q));
        lines.extend(
            guides(&sub, of, flat, folds)
                .iter()
                .map(|(q, i)| (put(q), v[*i as usize] as f32 + i.fract())),
        );
    }
    let mut sum: HashMap<i64, (P, f32)> = HashMap::new();
    for (i, x) in g.nodes.iter().enumerate().filter(|(_, x)| x.id > 0) {
        let e = sum.entry(x.folder).or_default();
        (0..3).for_each(|k| e.0[k] += p[i][k]);
        e.1 += 1.0;
    }
    for (i, x) in g.nodes.iter().enumerate().filter(|(_, x)| x.id < 0) {
        if let Some((s, w)) = sum.get(&x.id) {
            p[i] = s.map(|v| v / w);
        }
    }
    p
}
pub fn compute(g: &Graph, style: &str, flat: bool, folds: f32) -> Vec<P> {
    let n = g.nodes.len();
    let mut p = vec![[0f32; 3]; n];
    if let Some(of) = style.strip_prefix("multiverse") {
        return worlds(g, of.trim_start_matches(':'), flat, folds, &mut vec![]);
    }
    if let Some(f) = form(g, style, flat, folds, &mut vec![]) {
        let mut sum: HashMap<i64, (P, f32)> = HashMap::new();
        for (i, x) in g.nodes.iter().enumerate().filter(|(_, x)| x.id > 0) {
            p[i] = f(i);
            let e = sum.entry(x.folder).or_default();
            (0..3).for_each(|k| e.0[k] += p[i][k]);
            e.1 += 1.0;
        }
        // A folder sits in the middle of the documents it holds.
        for (i, x) in g.nodes.iter().enumerate().filter(|(_, x)| x.id < 0) {
            if let Some((s, w)) = sum.get(&x.id) {
                p[i] = s.map(|v| v / w);
                if style == "hole" {
                    // Nothing stays in the hole itself: on the ring, in the same direction.
                    let l = (0..3)
                        .map(|k| p[i][k] * p[i][k])
                        .sum::<f32>()
                        .sqrt()
                        .max(1e-3);
                    p[i] = p[i].map(|v| v / l * l.max(1.0));
                }
            }
        }
        return p;
    }
    match style {
        "neural" => {
            // Layers by how many steps a node is from the best connected one, like a drawn neural network.
            let adj = adjacency(g);
            let mut hop = vec![usize::MAX; n];
            let mut seeds: Vec<usize> = (0..n).collect();
            seeds.sort_by_key(|&i| std::cmp::Reverse(g.nodes[i].degree));
            let mut q = std::collections::VecDeque::new();
            for s in seeds {
                if hop[s] != usize::MAX {
                    continue;
                }
                hop[s] = 0;
                q.push_back(s);
                while let Some(i) = q.pop_front() {
                    for &(j, _) in &adj[i] {
                        if hop[j as usize] == usize::MAX {
                            hop[j as usize] = (hop[i] + 1).min(6);
                            q.push_back(j as usize);
                        }
                    }
                }
            }
            let mut layers: BTreeMap<usize, Vec<usize>> = BTreeMap::new();
            (0..n).for_each(|i| layers.entry(hop[i]).or_default().push(i));
            let c = layers.len().max(1) as f32;
            let big = layers.values().map(|v| v.len()).max().unwrap_or(1) as f32;
            for (l, (_, mut v)) in layers.into_iter().enumerate() {
                v.sort_by_key(|&i| (g.nodes[i].cluster, g.nodes[i].id));
                let r = 0.25 + 0.95 * (v.len() as f32 / big).sqrt();
                let x = (l as f32 + 0.5) / c * 3.0 - 1.5;
                let m = v.len();
                for (k, i) in v.into_iter().enumerate() {
                    let q = ball(k, m, r, true);
                    p[i] = if flat {
                        [x + q[0] * 0.18, q[1], 0.0]
                    } else {
                        [x + (unit(g.nodes[i].id, 1) - 0.5) * 0.06, q[0], q[1]]
                    };
                }
            }
        }
        "force" => p = force(g, flat),
        "tree" | "radial" => tree(g, style == "radial", flat, &mut p),
        "orbital" => {
            for (c, v) in groups(g).iter().enumerate() {
                let r0 = if c == 0 {
                    0.0
                } else {
                    0.42 + 0.95 * (c as f32 / 22.0).min(1.0).sqrt()
                };
                let a = c as f32 * 2.39996;
                let tilt = if flat {
                    0.0
                } else {
                    (unit(c as i64, 5) - 0.5) * 1.1
                };
                let mid = [
                    r0 * a.cos(),
                    if flat {
                        r0 * a.sin()
                    } else {
                        r0 * a.sin() * tilt.sin()
                    },
                    if flat { 0.0 } else { r0 * a.sin() * tilt.cos() },
                ];
                let rad = 0.05 + 0.30 * (v.len() as f32 / n as f32).sqrt();
                for (k, &i) in v.iter().enumerate() {
                    let ring = (k as f32).sqrt().floor();
                    let b = k as f32 * 2.39996 + ring;
                    let q = rad * (ring + 1.0) / ((v.len() as f32).sqrt() + 1.0);
                    let t = if flat {
                        0.0
                    } else {
                        (ring * 1.7 + c as f32).sin() * 0.7
                    };
                    p[i] = if flat {
                        [mid[0] + q * b.cos(), mid[1] + q * b.sin(), 0.0]
                    } else {
                        [
                            mid[0] + q * b.cos(),
                            mid[1] + q * b.sin() * t.sin(),
                            mid[2] + q * b.sin() * t.cos(),
                        ]
                    };
                }
            }
        }
        "clusters" => {
            let gs = groups(g);
            let rad = radii(&gs, n, flat);
            let at = spots(&rad, 1.06, flat);
            for (c, v) in gs.iter().enumerate() {
                for (k, &i) in v.iter().enumerate() {
                    let q = ball(k, v.len(), rad[c], flat);
                    p[i] = std::array::from_fn(|j| at[c][j] + q[j]);
                }
            }
            fit(&mut p, 1.25);
        }
        "galaxy" => {
            // One spiral around the best connected document. Every subject is an arm that winds from the core to the rim.
            let gs = groups(g);
            let each = if gs.len() < 3 { 3 } else { 1 };
            let want: Vec<f32> = gs
                .iter()
                .flat_map(|v| vec![0.25 + (v.len() as f32 / n as f32).sqrt(); each])
                .collect();
            let (all, mut from) = (want.iter().sum::<f32>(), 0.0);
            for (c, v) in gs.iter().enumerate() {
                for arm in 0..each {
                    let wide = want[c * each + arm] / all * TAU;
                    let mid = from + wide / 2.0;
                    from += wide;
                    let list: Vec<usize> = v.iter().skip(arm).step_by(each).copied().collect();
                    for (k, &i) in list.iter().enumerate() {
                        let id = g.nodes[i].id;
                        let nz = |s| (unit(id, s) + unit(id, s + 9) + unit(id, s + 18)) / 1.5 - 1.0;
                        let r = 0.13 + 1.4 * ((k as f32 + 0.5) / list.len() as f32).powf(0.62);
                        let a = mid + wind(r) + nz(1) * wide * 0.42;
                        let h = nz(3) * (0.20 * (-r * 3.0).exp() + 0.018);
                        p[i] = if flat {
                            [r * a.cos(), r * a.sin(), 0.0]
                        } else {
                            [r * a.cos(), h, r * a.sin()]
                        };
                    }
                }
            }
            if let Some(i) = (0..n)
                .filter(|&i| g.nodes[i].id > 0)
                .max_by_key(|&i| (g.nodes[i].degree, -g.nodes[i].id))
            {
                p[i] = [0.0; 3];
            }
        }
        "cosmos" => {
            // Every subject is a loose star cluster around its best connected documents, far apart in deep space.
            let gs = groups(g);
            let rad = radii(&gs, n, flat);
            let at = spots(&rad, 1.5, flat);
            for (c, v) in gs.iter().enumerate() {
                for (k, &i) in v.iter().enumerate() {
                    let t = ((k as f32 + 0.5) / v.len() as f32).powf(0.55);
                    let q = ball(k, v.len(), 1.0, flat);
                    let l = q.iter().map(|x| x * x).sum::<f32>().sqrt().max(1e-4);
                    let r = rad[c] * t * (0.75 + 0.9 * unit(g.nodes[i].id, 21));
                    p[i] = std::array::from_fn(|j| at[c][j] + q[j] / l * r);
                }
            }
            fit(&mut p, 1.7);
        }
        "galaxies" => {
            // Every subject is its own tilted spiral with its best connected documents in the core.
            let gs = groups(g);
            let rad: Vec<f32> = radii(&gs, n, true).iter().map(|r| r * 1.1).collect();
            let at = spots(&rad, 1.02, flat);
            for (c, v) in gs.iter().enumerate() {
                let arms = if v.len() > 60 { 3.0 } else { 2.0 };
                let (a, b) = (unit(c as i64, 31) * TAU, (unit(c as i64, 32) - 0.5) * 1.7);
                for (k, &i) in v.iter().enumerate() {
                    let id = g.nodes[i].id;
                    let t = ((k as f32 + 0.5) / v.len() as f32).sqrt();
                    let nz = |s| (unit(id, s) + unit(id, s + 9) + unit(id, s + 18)) / 1.5 - 1.0;
                    let w = (k as f32 % arms) / arms * TAU
                        + (1.0 + t * 6.0).ln() * 2.3
                        + nz(1) * (0.9 - 0.55 * t);
                    let r = rad[c] * (t + nz(2) * 0.06).abs();
                    let (x, z) = (r * w.cos(), r * w.sin());
                    let y = nz(3) * rad[c] * (0.04 + 0.22 * (-t * 5.0).exp());
                    p[i] = if flat {
                        [at[c][0] + x, at[c][1] + z, 0.0]
                    } else {
                        let (y, z) = (y * b.cos() - z * b.sin(), y * b.sin() + z * b.cos());
                        [
                            at[c][0] + x * a.cos() + z * a.sin(),
                            at[c][1] + y,
                            at[c][2] - x * a.sin() + z * a.cos(),
                        ]
                    };
                }
            }
            fit(&mut p, 1.45);
        }
        "burst" => {
            // Every top folder is a point near the middle that sends its files out in a beam.
            let mut by: BTreeMap<i64, Vec<usize>> = BTreeMap::new();
            for (i, x) in g.nodes.iter().enumerate().filter(|(_, x)| x.id > 0) {
                by.entry(-bone(g, x)).or_default().push(i);
            }
            if by.len() < 2 {
                // Everything in one folder: then every subject is a beam.
                by = (0..).map(|c| i64::MAX - c).zip(groups(g)).collect();
            }
            let m = by.len();
            for (c, (id, v)) in by.into_iter().enumerate() {
                let (y, a) = (1.0 - 2.0 * (c as f32 + 0.5) / m as f32, c as f32 * 2.399_96);
                let q = (1.0 - y * y).sqrt();
                let axis = if flat {
                    let a = (c as f32 + 0.5) / m as f32 * TAU;
                    [a.cos(), a.sin(), 0.0]
                } else {
                    [q * a.cos(), y, q * a.sin()]
                };
                let share = (v.len() as f32 / n as f32).sqrt();
                let from = if m > 1 { 0.2 + 0.3 * unit(id, 7) } else { 0.0 };
                if let Some(&i) = g.idx.get(&-id) {
                    p[i] = axis.map(|x| x * from);
                }
                let wide = if m > 1 { 0.5 + 0.9 * share } else { 9.0 };
                for i in v {
                    let nz = |s| unit(g.nodes[i].id, s) + unit(g.nodes[i].id, s + 9) - 1.0;
                    let mut d: P = std::array::from_fn(|j| axis[j] + wide * nz(j as i64 * 3 + 1));
                    if flat {
                        d[2] = 0.0;
                    }
                    let l = d.iter().map(|x| x * x).sum::<f32>().sqrt().max(1e-4);
                    let r = 0.3 + (0.35 + 0.65 * share) * (0.35 + 0.65 * unit(g.nodes[i].id, 33));
                    p[i] = std::array::from_fn(|j| axis[j] * from + d[j] / l * r);
                }
            }
        }
        "core" => {
            // The best connected document is the sun. Every subject is a bundle of rays around it, its own best
            // connected documents close in. The latest changes circle outside.
            let mut files: Vec<usize> = (0..n).filter(|&i| g.nodes[i].id > 0).collect();
            files.sort_by_key(|&i| (std::cmp::Reverse(g.nodes[i].degree), g.nodes[i].id));
            let sun = files.first().copied();
            files.sort_by_key(|&i| (std::cmp::Reverse(g.nodes[i].modified), g.nodes[i].id));
            files.retain(|&i| Some(i) != sun);
            files.truncate((n / 12).min(10));
            let turn = |i: usize, s: i64| unit(g.nodes[i].id, s) * TAU;
            for (c, v) in groups(g).iter().enumerate() {
                let (y, a) = (
                    1.0 - 2.0 * (((c as f32 + 0.5) * 0.618_034).fract()),
                    c as f32 * 2.399_96,
                );
                let q = (1.0 - y * y).sqrt();
                let axis = if flat {
                    [a.cos(), a.sin(), 0.0]
                } else {
                    [q * a.cos(), y, q * a.sin()]
                };
                let wide = 0.35 + 1.5 * (v.len() as f32 / n as f32).sqrt();
                for (k, &i) in v.iter().enumerate() {
                    let t = (k as f32 + 0.5) / v.len() as f32;
                    let nz = |s| unit(g.nodes[i].id, s) + unit(g.nodes[i].id, s + 9) - 1.0;
                    let mut d: P =
                        std::array::from_fn(|j| axis[j] + wide * (0.35 + t) * nz(j as i64 * 3 + 1));
                    if flat {
                        d[2] = 0.0;
                    }
                    let l = d.iter().map(|x| x * x).sum::<f32>().sqrt().max(1e-4);
                    let r = 0.26 + 0.86 * t.powf(0.6) + 0.12 * nz(31);
                    p[i] = d.map(|x| x / l * r);
                }
            }
            for (k, i) in files.into_iter().enumerate() {
                let (a, tilt, r) = (
                    turn(i, 41),
                    (unit(g.nodes[i].id, 42) - 0.5) * 1.1,
                    1.36 + 0.028 * k as f32,
                );
                p[i] = if flat {
                    [r * a.cos(), r * a.sin(), 0.0]
                } else {
                    [
                        r * a.cos() * tilt.cos(),
                        r * tilt.sin(),
                        r * a.sin() * tilt.cos(),
                    ]
                };
            }
            if let Some(i) = sun {
                p[i] = [0.0; 3];
            }
        }
        "matrix" => {
            // Every subject is a block of cells on one shared lattice, best connected documents in the top layer.
            let gs = groups(g);
            let layers = |m: usize| {
                if flat {
                    1
                } else {
                    ((m as f32).cbrt() * 0.8).round().clamp(1.0, 9.0) as usize
                }
            };
            let side: Vec<i32> = gs
                .iter()
                .map(|v| (v.len() as f32 / layers(v.len()) as f32).sqrt().ceil() as i32)
                .collect();
            let mut at: Vec<(i32, i32)> = vec![];
            for (c, s) in side.iter().enumerate() {
                let free = |x: i32, y: i32| {
                    at.iter().zip(&side).all(|((ox, oy), o)| {
                        (x - ox).abs() * 2 >= s + o + 4 || (y - oy).abs() * 2 >= s + o + 4
                    })
                };
                let spot = (0..60_000)
                    .map(|k| ball(k, 60_000, 260.0, true))
                    .map(|q| (q[0] as i32 * 2, q[1] as i32 * 2))
                    .find(|q| free(q.0, q.1));
                at.push(spot.unwrap_or((400 + c as i32 * 60, 0)));
            }
            for (c, v) in gs.iter().enumerate() {
                let (s, l) = (side[c].max(1) as usize, layers(v.len()) as f32);
                for (k, &i) in v.iter().enumerate() {
                    let (x, y) = (
                        (k % s) as f32 - (s as f32 - 1.0) / 2.0 + at[c].0 as f32,
                        (k / s % s) as f32 - (s as f32 - 1.0) / 2.0 + at[c].1 as f32,
                    );
                    let h = (l - 1.0) / 2.0 - (k / (s * s)) as f32;
                    p[i] = if flat { [x, y, 0.0] } else { [x, h * 1.3, y] };
                }
            }
            // One scale for everything, so the lattice stays a lattice.
            let m = p.iter().flatten().fold(1.0f32, |a, b| a.max(b.abs()));
            p.iter_mut().flatten().for_each(|x| *x *= 1.45 / m.max(6.0));
        }
        "minimal" => {
            let mut k = 0;
            for v in groups(g) {
                for i in v {
                    let q = ball(k, n, 1.25, true);
                    p[i] = if flat {
                        q
                    } else {
                        [q[0], q[1], (q[0] * 2.0).sin() * 0.12]
                    };
                    k += 1;
                }
            }
        }
        _ => {
            return brain(g, flat);
        }
    }
    p
}

/// How far a spiral has turned at this distance from its core.
fn wind(r: f32) -> f32 {
    3.1 * (1.0 + 3.0 * r).ln()
}
/// The fine lines a style is drawn with besides its files, such as the edges of a block or the crest of a mountain.
pub fn guides(g: &Graph, style: &str, flat: bool, folds: f32) -> Lines {
    let mut out = vec![];
    if let Some(of) = style.strip_prefix("multiverse") {
        worlds(g, of.trim_start_matches(':'), flat, folds, &mut out);
    } else {
        form(g, style, flat, folds, &mut out);
    }
    out
}
fn brain(g: &Graph, flat: bool) -> Vec<P> {
    let n = g.nodes.len();
    let mut p = vec![[0f32; 3]; n];
    for (i, x) in g.nodes.iter().enumerate().filter(|(_, x)| x.id > 0) {
        p[i] = slot_pos(x.slot.max(0), x.id);
    }
    // The spine: every top folder is a stretch of it, the oldest at the top, as long as its share of the files.
    let mut bones: BTreeMap<i64, Vec<usize>> = BTreeMap::new();
    for (i, x) in g
        .nodes
        .iter()
        .enumerate()
        .filter(|(_, x)| x.id > 0 && x.slot >= SPINE)
    {
        bones.entry(-bone(g, x)).or_default().push(i);
    }
    let all: usize = bones.values().map(|v| v.len()).sum();
    let levels = (all / 7).clamp(bones.len(), LEVELS.max(bones.len()));
    let mut room: Vec<usize> = vec![1; bones.len()];
    for _ in bones.len()..levels {
        let k = (0..room.len())
            .zip(bones.values())
            .max_by(|(a, x), (b, y)| (x.len() * room[*b]).cmp(&(y.len() * room[*a])))
            .unwrap()
            .0;
        room[k] += 1;
    }
    let h = (LONG / levels.max(1) as f32).min(0.115);
    let mid = |l: f32| column((l + 0.5) * h);
    let mut fixed: HashMap<i64, P> = HashMap::new();
    let mut first = 0;
    for ((id, mut v), n) in bones.into_iter().zip(room) {
        fixed.insert(-id, mid(first as f32 + (n - 1) as f32 / 2.0));
        v.sort_by_key(|&i| g.nodes[i].slot);
        for (j, &i) in v.iter().enumerate() {
            let (l, k) = (first + j % n, j / n);
            let (c, u) = (mid(l as f32), (l as f32 + 0.5) / levels as f32);
            // The vertebra comes first. When it is complete, most further files form the back around it.
            let q = if k >= BONE && k % 4 != 0 && !flat {
                back(l as f32 * h / LONG, h, SEQ + (k + l * 4001) as i64)
            } else {
                vertebra(k, v.len().div_ceil(n), l, u, h, SEQ + (k + l * 4001) as i64)
            };
            p[i] = std::array::from_fn(|a| c[a] + q[a]);
        }
        first += n;
    }
    // A folder sits in the middle of what it holds, deepest folders first.
    let mut sum: HashMap<i64, (P, f32)> = HashMap::new();
    let mut order: Vec<usize> = (0..n).collect();
    order.sort_by_key(|&i| {
        (
            g.nodes[i].id < 0,
            std::cmp::Reverse(g.nodes[i].path.matches(['/', '\\']).count()),
        )
    });
    for i in order {
        let x = &g.nodes[i];
        if x.id < 0 {
            if let Some(q) = fixed.get(&x.id) {
                p[i] = *q;
            } else if let Some((s, w)) = sum.get(&x.id) {
                p[i] = std::array::from_fn(|k| s[k] / w);
                if x.folder == 0 {
                    p[i] = [0.0, -0.45, -0.2]; // the vault itself: where the spine meets the brain
                }
            }
        }
        let e = sum.entry(x.folder).or_insert(([0.0; 3], 0.0));
        (0..3).for_each(|k| e.0[k] += p[i][k]);
        e.1 += 1.0;
    }
    let place = |i: usize, mut q: P| {
        // The head is drawn half as large again as the spine it sits on.
        let x = &g.nodes[i];
        if if x.id > 0 {
            x.slot < SPINE
        } else {
            q[1] > -0.62
        } {
            let neck = [0.0, -0.62, -0.2];
            q = std::array::from_fn(|k| neck[k] + (q[k] - neck[k]) * 1.5);
        }
        posed(q, flat)
    };
    p.iter_mut()
        .enumerate()
        .for_each(|(i, q)| *q = place(i, *q));
    p
}

fn adjacency(g: &Graph) -> Vec<Vec<(u32, f32)>> {
    let mut a = vec![vec![]; g.nodes.len()];
    for Edge { a: x, b: y, w, .. } in &g.edges {
        let (i, j) = (g.idx[x], g.idx[y]);
        a[i].push((j as u32, *w));
        a[j].push((i as u32, *w));
    }
    a
}

fn fit(p: &mut [P], r: f32) {
    if p.is_empty() {
        return;
    }
    let c: P = std::array::from_fn(|k| p.iter().map(|q| q[k]).sum::<f32>() / p.len() as f32);
    let mut d: Vec<f32> = p
        .iter()
        .map(|q| (0..3).map(|k| (q[k] - c[k]).powi(2)).sum::<f32>().sqrt())
        .collect();
    d.sort_by(f32::total_cmp);
    let s = r / d[d.len() * 97 / 100].max(1e-6);
    // Outliers are pulled in so that a few loose notes do not shrink everything else.
    p.iter_mut().for_each(|q| {
        let v: P = std::array::from_fn(|k| (q[k] - c[k]) * s);
        let l = v.iter().map(|x| x * x).sum::<f32>().sqrt();
        let f = if l > r {
            (r + (l - r).ln_1p() * 0.3) / l
        } else {
            1.0
        };
        *q = v.map(|x| x * f);
    });
}

fn tree(g: &Graph, radial: bool, flat: bool, p: &mut [P]) {
    let mut kids: BTreeMap<i64, Vec<usize>> = BTreeMap::new();
    for (i, n) in g.nodes.iter().enumerate() {
        kids.entry(if g.idx.contains_key(&n.folder) {
            n.folder
        } else {
            0
        })
        .or_default()
        .push(i);
    }
    kids.values_mut()
        .for_each(|v| v.sort_by_key(|&i| (g.nodes[i].id > 0, g.nodes[i].path.clone())));
    // Depth-first: files take consecutive leaf positions, folders the middle of theirs.
    let mut leaf = 0f32;
    let mut info = vec![(0f32, 0usize); g.nodes.len()];
    fn walk(
        id: i64,
        depth: usize,
        g: &Graph,
        kids: &BTreeMap<i64, Vec<usize>>,
        leaf: &mut f32,
        info: &mut [(f32, usize)],
    ) -> (f32, f32) {
        let (mut lo, mut hi) = (f32::MAX, f32::MIN);
        for &i in kids.get(&id).into_iter().flatten() {
            let (a, b) = if g.nodes[i].id < 0 {
                walk(g.nodes[i].id, depth + 1, g, kids, leaf, info)
            } else {
                *leaf += 1.0;
                (*leaf, *leaf)
            };
            info[i] = ((a + b) / 2.0, depth);
            lo = lo.min(a);
            hi = hi.max(b);
        }
        *leaf += 0.6;
        (lo.min(*leaf), hi.max(0.0))
    }
    walk(0, 1, g, &kids, &mut leaf, &mut info);
    let deep = info.iter().map(|x| x.1).max().unwrap_or(1).max(1) as f32;
    for (i, n) in g.nodes.iter().enumerate() {
        let (at, d) = info[i];
        let t = at / leaf.max(1.0);
        let j = if n.id > 0 { unit(n.id, 3) } else { 0.0 };
        let level = (d as f32 + j * 0.75) / (deep + 0.75);
        p[i] = match (radial, flat) {
            (true, true) => [
                1.35 * level * (t * TAU).cos(),
                1.35 * level * (t * TAU).sin(),
                0.0,
            ],
            (true, false) => {
                let y = 1.0 - 2.0 * t;
                let a = t * TAU * (g.nodes.len() as f32).sqrt().min(40.0);
                let s = (1.0 - y * y).max(0.0).sqrt();
                [
                    1.35 * level * s * a.cos(),
                    1.35 * level * y,
                    1.35 * level * s * a.sin(),
                ]
            }
            (false, true) => [t * 3.2 - 1.6, 1.0 - 2.0 * level, 0.0],
            (false, false) => {
                let r = 0.12 + 1.15 * level;
                [r * (t * TAU).cos(), 1.05 - 2.1 * level, r * (t * TAU).sin()]
            }
        };
    }
}

// ---- force-directed ----------------------------------------------------------------------------------------

struct Cell {
    mid: P,
    mass: f32,
    size: f32,
    kids: [u32; 8],
    leaf: u32,
}
const NONE: u32 = u32::MAX;
fn octree(p: &[P]) -> Vec<Cell> {
    let m = p.iter().flatten().fold(1e-3f32, |a, b| a.max(b.abs()));
    let mut t = vec![Cell {
        mid: [0.0; 3],
        mass: 0.0,
        size: m * 2.0,
        kids: [NONE; 8],
        leaf: NONE,
    }];
    let mut cen = vec![[0f32; 3]];
    for (i, q) in p.iter().enumerate() {
        let mut item = Some(i as u32);
        let mut c = 0usize;
        let mut pos = *q;
        for depth in 0.. {
            let cell = &mut t[c];
            if cell.mass == 0.0 || depth > 24 {
                let w = cell.mass;
                (0..3).for_each(|k| cell.mid[k] = (cell.mid[k] * w + pos[k]) / (w + 1.0));
                cell.mass += 1.0;
                cell.leaf = if w == 0.0 { item.take().unwrap() } else { NONE };
                break;
            }
            // A leaf that gets company hands its point down first.
            if cell.leaf != NONE {
                let o = cell.leaf;
                cell.leaf = NONE;
                let op = p[o as usize];
                let k = child(&mut t, &mut cen, c, &op);
                t[k].mid = op;
                t[k].mass = 1.0;
                t[k].leaf = o;
            }
            let cell = &mut t[c];
            let w = cell.mass;
            (0..3).for_each(|k| cell.mid[k] = (cell.mid[k] * w + pos[k]) / (w + 1.0));
            cell.mass += 1.0;
            c = child(&mut t, &mut cen, c, &pos);
            pos = *q;
        }
    }
    t
}
fn child(t: &mut Vec<Cell>, cen: &mut Vec<P>, c: usize, q: &P) -> usize {
    let o = cen[c];
    let k = (q[0] > o[0]) as usize | ((q[1] > o[1]) as usize) << 1 | ((q[2] > o[2]) as usize) << 2;
    if t[c].kids[k] == NONE {
        let s = t[c].size / 2.0;
        t[c].kids[k] = t.len() as u32;
        t.push(Cell {
            mid: [0.0; 3],
            mass: 0.0,
            size: s,
            kids: [NONE; 8],
            leaf: NONE,
        });
        cen.push(std::array::from_fn(|i| {
            o[i] + if k >> i & 1 == 1 { s / 2.0 } else { -s / 2.0 }
        }));
    }
    t[c].kids[k] as usize
}

fn force(g: &Graph, flat: bool) -> Vec<P> {
    let n = g.nodes.len();
    let adj = adjacency(g);
    let mut p = compute(g, "clusters", flat, 1.0);
    let steps = match n {
        0..=1500 => 220,
        1501..=6000 => 130,
        6001..=20000 => 70,
        _ => 36,
    };
    let k = 2.2 / (n.max(1) as f32).powf(if flat { 0.5 } else { 0.38 });
    let mut heat = 0.12f32;
    for _ in 0..steps {
        let t = octree(&p);
        let mv: Vec<P> = (0..n)
            .into_par_iter()
            .map(|i| {
                let q = p[i];
                let mut f = [0f32; 3];
                let mut st = vec![0usize];
                while let Some(c) = st.pop() {
                    let c = &t[c];
                    if c.mass == 0.0 || c.leaf == i as u32 {
                        continue;
                    }
                    let d: P = std::array::from_fn(|j| q[j] - c.mid[j]);
                    let r2 = d.iter().map(|x| x * x).sum::<f32>() + 1e-5;
                    if c.leaf != NONE
                        || c.size * c.size < 0.8 * r2
                        || c.kids.iter().all(|x| *x == NONE)
                    {
                        let s = k * k * c.mass / r2;
                        (0..3).for_each(|j| f[j] += d[j] * s);
                    } else {
                        st.extend(c.kids.iter().filter(|x| **x != NONE).map(|x| *x as usize));
                    }
                }
                let hub = 1.0 / (adj[i].len() as f32).sqrt().max(1.0);
                for &(j, w) in &adj[i] {
                    let o = p[j as usize];
                    let d: P = std::array::from_fn(|x| o[x] - q[x]);
                    let r = d.iter().map(|x| x * x).sum::<f32>().sqrt();
                    let s = r / k * (0.35 + w) * hub;
                    (0..3).for_each(|x| f[x] += d[x] * s);
                }
                (0..3).for_each(|x| f[x] -= q[x] * 0.6);
                let l = f.iter().map(|x| x * x).sum::<f32>().sqrt().max(1e-6);
                f.map(|x| x / l * l.min(heat))
            })
            .collect();
        p.iter_mut()
            .zip(&mv)
            .for_each(|(q, m)| (0..3).for_each(|j| q[j] += m[j]));
        if flat {
            p.iter_mut().for_each(|q| q[2] = 0.0);
        }
        heat *= 0.985;
    }
    fit(&mut p, 1.3);
    p
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::graph::Node;
    fn sample(n: i64) -> Graph {
        let mut g = Graph::default();
        for i in 1..=n {
            g.nodes.push(Node {
                id: i,
                name: i.to_string(),
                path: format!("/r/{i}"),
                kind: 0,
                cluster: i % 5,
                folder: -1,
                size: 1,
                created: 0,
                modified: 0,
                added: 0,
                fav: false,
                err: false,
                broken: false,
                color: None,
                alias: vec![],
                degree: 1,
                slot: -1,
            });
        }
        g.nodes.push(Node {
            id: -1,
            folder: 0,
            path: "/r".into(),
            ..g.nodes[0].clone()
        });
        g.idx = g.nodes.iter().enumerate().map(|(i, n)| (n.id, i)).collect();
        g.edges = (2..=n)
            .map(|i| Edge {
                a: i - 1,
                b: i,
                kind: 1,
                w: 1.0,
            })
            .collect();
        g
    }
    #[test]
    fn blocks_share_out_the_whole_plot() {
        let mut out = vec![];
        share(&[5.0, 3.0, 1.0, 1.0], [0.0, 0.0, 4.0, 2.5], &mut out);
        let areas: Vec<f32> = out.iter().map(|r| r[2] * r[3]).collect();
        assert!(
            areas
                .iter()
                .zip([5.0, 3.0, 1.0, 1.0])
                .all(|(a, b)| (a - b).abs() < 1e-3),
            "{areas:?}"
        );
    }
    #[test]
    fn every_style_places_every_node() {
        let mut g = sample(400);
        assign_slots(&mut g, false);
        for s in STYLES {
            for flat in [false, true] {
                let p = compute(&g, s, flat, 1.0);
                assert_eq!(p.len(), 401);
                assert!(
                    p.iter().flatten().all(|x| x.is_finite() && x.abs() < 4.0),
                    "{s}"
                );
                assert!(!flat || p.iter().all(|q| q[2] == 0.0), "{s} is not flat");
                let spread: HashSet<[i32; 3]> =
                    p.iter().map(|q| q.map(|x| (x * 1000.0) as i32)).collect();
                assert!(spread.len() > 340, "{s} piles nodes up: {}", spread.len());
            }
        }
    }
    #[test]
    fn every_subject_gets_a_universe_of_its_own() {
        let mut g = sample(400);
        assign_slots(&mut g, false);
        for style in [
            "multiverse",
            "multiverse:heart",
            "multiverse:brain",
            "multiverse:clusters",
        ] {
            for flat in [false, true] {
                let p = compute(&g, style, flat, 1.0);
                assert!(
                    p.iter().flatten().all(|x| x.is_finite() && x.abs() < 4.0),
                    "{style}"
                );
                assert!(
                    !flat || p.iter().all(|q| q[2] == 0.0),
                    "{style} is not flat"
                );
                let of = |c: i64| -> Vec<P> {
                    (0..400)
                        .filter(|&i| g.nodes[i].cluster == c)
                        .map(|i| p[i])
                        .collect()
                };
                let mid = |v: &[P]| -> P {
                    std::array::from_fn(|k| v.iter().map(|q| q[k]).sum::<f32>() / v.len() as f32)
                };
                let mids: Vec<P> = (0..5).map(|c| mid(&of(c))).collect();
                let near = |q: &P| {
                    (0..5)
                        .min_by(|&a, &b| dist(q, &mids[a]).total_cmp(&dist(q, &mids[b])))
                        .unwrap()
                };
                let own = (0..5)
                    .map(|c| of(c as i64).iter().filter(|q| near(q) == c).count())
                    .sum::<usize>();
                assert!(own > 390, "{style} mixes its universes: {own}");
            }
        }
    }
    fn dist(a: &P, b: &P) -> f32 {
        (0..3).map(|k| (a[k] - b[k]).powi(2)).sum::<f32>().sqrt()
    }
    #[test]
    fn files_form_a_brain_with_a_spine_below() {
        let mut g = sample(600);
        for f in 2..=6 {
            g.nodes.push(Node {
                id: -f,
                folder: -1,
                path: format!("/r/{f}"),
                ..g.nodes[0].clone()
            });
            g.idx.insert(-f, g.nodes.len() - 1);
        }
        (0..600).for_each(|i| g.nodes[i].folder = -2 - (i as i64 % 5));
        assign_slots(&mut g, false);
        let p = compute(&g, "brain", false, 1.0);
        let (low, high): (Vec<usize>, Vec<usize>) =
            (0..600).partition(|&i| g.nodes[i].slot >= SPINE);
        assert_eq!(low.len(), 150);
        assert!(low.iter().all(|&i| p[i][1] < -0.6) && high.iter().all(|&i| p[i][1] > -0.85));
        // Each folder is one stretch of the spine, below the one made before it.
        let y = |f: i64| p[g.idx[&f]][1];
        assert!((3..=6).all(|f| y(-f) < y(1 - f)));
        // A form is never drawn by anything but files, and an empty vault has none.
        assert!(STYLES
            .iter()
            .all(|s| compute(&Graph::default(), s, false, 1.0).is_empty()
                && guides(&Graph::default(), s, false, 1.0).is_empty()));
        let before: Vec<i64> = g.nodes.iter().map(|n| n.slot).collect();
        assign_slots(&mut g, false);
        assert_eq!(before, g.nodes.iter().map(|n| n.slot).collect::<Vec<_>>());
    }
    #[test]
    fn shapes_hold_with_few_documents_and_any_folds() {
        for n in [1, 2, 30] {
            let mut g = sample(n);
            assign_slots(&mut g, false);
            for s in STYLES {
                for folds in [0.2, 1.0, 3.0] {
                    let p = compute(&g, s, false, folds);
                    let d = guides(&g, s, false, folds);
                    let ok = |q: &P| q.iter().all(|x| x.is_finite() && x.abs() < 9.0);
                    assert!(
                        p.iter().all(ok)
                            && d.len() % 2 == 0
                            && d.iter().all(|(q, i)| ok(q) && g.nodes[*i as usize].id > 0),
                        "{s} {n} {folds}"
                    );
                }
            }
        }
    }
    #[test]
    fn a_form_is_full_size_from_the_start_and_fills_from_the_outside() {
        let size = |p: &[P]| -> P {
            std::array::from_fn(|k| {
                let v = || p.iter().map(|q| q[k]);
                v().fold(f32::MIN, f32::max) - v().fold(f32::MAX, f32::min)
            })
        };
        // How many files lie well inside a ball or a brain.
        let inside = |s: &str, n: i64| {
            let mut g = sample(n);
            assign_slots(&mut g, false);
            let p = compute(&g, s, false, 1.0);
            let deep = (0..n as usize)
                .filter(|&i| match s {
                    "brain" => g.nodes[i].slot < SPINE && g.nodes[i].slot >= OUTER as i64,
                    _ => dist(&p[i], &[0.0; 3]) < 1.2,
                })
                .count();
            let body: Vec<P> = (0..n as usize)
                .filter(|&i| s != "brain" || g.nodes[i].slot < SPINE)
                .map(|i| p[i])
                .collect();
            (size(&body), deep)
        };
        for s in ["globe", "brain"] {
            let ((few, a), (many, b)) = (inside(s, 100), inside(s, 6000));
            assert!(
                (0..3).all(|k| few[k] > many[k] * 0.8),
                "{s} {few:?} {many:?}"
            );
            assert!(a == 0 && b > 300, "{s} {a} {b}");
        }
    }
    #[test]
    fn more_documents_than_places_still_make_every_form() {
        let mut g = sample(90_000);
        assign_slots(&mut g, false);
        for i in 90_001..=92_000 {
            g.nodes.push(Node {
                id: i,
                slot: -1,
                ..g.nodes[0].clone()
            });
            g.idx.insert(i, g.nodes.len() - 1);
        }
        assign_slots(&mut g, false);
        assign_slots(&mut g, true);
        assert!(g.nodes.iter().all(|n| n.id < 0 || n.slot >= 0));
        STYLES.par_iter().for_each(|s| {
            let t = std::time::Instant::now();
            let p = compute(&g, s, false, 1.0);
            assert!(p.iter().flatten().all(|x| x.is_finite()), "{s}");
            eprintln!("{s} {:?}", t.elapsed());
        });
    }
    #[test]
    fn places_are_unique_and_stable() {
        let mut g = sample(3000);
        assign_slots(&mut g, false);
        let a: Vec<i64> = g.nodes[..3000].iter().map(|n| n.slot).collect();
        assert_eq!(a.iter().collect::<HashSet<_>>().len(), 3000);
        for i in 3001..=3050 {
            g.nodes.push(Node {
                id: i,
                slot: -1,
                ..g.nodes[0].clone()
            });
            g.idx.insert(i, g.nodes.len() - 1);
        }
        assign_slots(&mut g, false);
        assert_eq!(
            a,
            g.nodes[..3000].iter().map(|n| n.slot).collect::<Vec<_>>()
        );
        assert_eq!(
            g.nodes
                .iter()
                .filter(|n| n.id > 0)
                .map(|n| n.slot)
                .collect::<HashSet<_>>()
                .len(),
            3050
        );
    }
}
