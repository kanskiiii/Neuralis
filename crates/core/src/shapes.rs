//! The constellations: surfaces, curves and things seen in the sky, drawn by files and nothing else.
use crate::graph::Graph;
use crate::layout::{line, trace, unit, Form, Lines, OUTER, P};
use std::collections::BTreeMap;
use std::f32::consts::{PI, TAU};

pub(crate) fn nz(id: i64, s: i64) -> f32 {
    (unit(id, s) + unit(id, s + 9) + unit(id, s + 18)) / 1.5 - 1.0
}
/// A soft round cloud.
fn puff(id: i64, s: i64, r: f32) -> P {
    std::array::from_fn(|k| nz(id, s + k as i64 * 2) * r)
}
fn add(a: P, b: P) -> P {
    std::array::from_fn(|k| a[k] + b[k])
}
fn mul(a: P, f: f32) -> P {
    a.map(|x| x * f)
}
fn mix(a: P, b: P, t: f32) -> P {
    std::array::from_fn(|k| a[k] + (b[k] - a[k]) * t)
}
fn norm(a: P) -> P {
    mul(
        a,
        1.0 / a.iter().map(|x| x * x).sum::<f32>().sqrt().max(1e-6),
    )
}
fn cross(a: P, b: P) -> P {
    [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ]
}
pub(crate) fn turn(p: P, a: f32, i: usize, j: usize) -> P {
    let mut q = p;
    q[i] = p[i] * a.cos() - p[j] * a.sin();
    q[j] = p[i] * a.sin() + p[j] * a.cos();
    q
}
/// Place k of n, spread evenly over a ball.
fn on_ball(k: f32, n: usize) -> P {
    let (y, a) = (1.0 - 2.0 * (k + 0.5) / n.max(1) as f32, k * 2.399_96);
    let r = (1.0 - y * y).max(0.0).sqrt();
    [r * a.cos(), y, r * a.sin()]
}
fn globe(u: f32, v: f32) -> P {
    let (y, a) = (1.0 - 2.0 * v, TAU * u);
    let r = (1.0 - y * y).max(0.0).sqrt();
    [r * a.cos(), y, r * a.sin()]
}
fn tube(c: impl Fn(f32) -> P, u: f32, v: f32, r: f32) -> P {
    let (a, b) = (c(u), c(u + 1e-3));
    let t = norm(add(b, mul(a, -1.0)));
    let s = norm(cross(t, [0.13, 0.97, 0.21]));
    let n = cross(t, s);
    let w = TAU * v;
    add(a, add(mul(s, r * w.cos()), mul(n, r * w.sin())))
}
/// The path of a point pushed around by a formula, fitted into the view.
fn drift(f: impl Fn(P) -> P, mut p: P, dt: f32) -> Vec<P> {
    let mut v = Vec::with_capacity(9000);
    for i in 0..9800 {
        let half = add(p, mul(f(p), dt / 2.0));
        p = add(p, mul(f(half), dt));
        if i >= 800 {
            v.push(p);
        }
    }
    let lo = v.iter().fold([f32::MAX; 3], |a, p| {
        std::array::from_fn(|k| a[k].min(p[k]))
    });
    let hi = v.iter().fold([f32::MIN; 3], |a, p| {
        std::array::from_fn(|k| a[k].max(p[k]))
    });
    let half = (0..3).map(|k| (hi[k] - lo[k]) / 2.0).fold(1e-3, f32::max);
    v.iter()
        .map(|p| std::array::from_fn(|k| (p[k] - (lo[k] + hi[k]) / 2.0) / half * 1.55))
        .collect()
}
/// Four directions squeezed into three: the cube inside a cube.
fn hyper(u: f32, v: f32) -> P {
    let e = (u * 32.0).min(31.99);
    let (axis, bits, t) = (e as usize / 8, e as usize % 8, e.fract());
    let (mut q, mut b) = ([0f32; 4], 0);
    for (k, x) in q.iter_mut().enumerate() {
        *x = if k == axis {
            2.0 * t - 1.0
        } else {
            b += 1;
            if bits >> (b - 1) & 1 == 1 {
                1.0
            } else {
                -1.0
            }
        };
    }
    let (x, w) = (q[0], q[3]);
    let a = 0.42f32;
    (q[0], q[3]) = (x * a.cos() - w * a.sin(), x * a.sin() + w * a.cos());
    let k = 1.75 / (2.9 - q[3]);
    let w = TAU * v;
    [
        q[0] * k + 0.02 * w.cos(),
        q[1] * k + 0.02 * w.sin(),
        q[2] * k + 0.02 * (w * 2.0).sin(),
    ]
}
fn lens(a: f32, m: f32, n: f32) -> f32 {
    ((m * a / 4.0).cos().abs() + (m * a / 4.0).sin().abs()).powf(-1.0 / n)
}

/// The other side of a point on a surface. Between the two lies the inside: across a tube, across a round body, or
/// across a heart. Some surfaces are open and have no inside.
fn across(style: &str, u: f32, v: f32) -> Option<(f32, f32)> {
    match style {
        "torus" | "knot" | "lissajous" | "infinity" | "shell" => Some((u, (v + 0.5).fract())),
        "globe" | "gem" | "hourglass" | "jelly" | "tornado" | "urchin" => {
            Some(((u + 0.5).fract(), v))
        }
        "heart" => Some((1.0 - u, v)),
        _ => None,
    }
}
/// A surface or curve, the number of lines its outline has in both directions, and the share that follows the first.
type Surface = (Box<dyn Fn(f32, f32) -> P>, f32, f32, f32);
fn surface(style: &str, folds: f32) -> Option<Surface> {
    let many = |x: f32| (x * folds).round().max(1.0);
    let path = |v: Vec<P>| -> Box<dyn Fn(f32, f32) -> P> {
        Box::new(move |u, w| {
            let at = u * (v.len() - 2) as f32;
            let (i, a) = (at as usize, TAU * w);
            let p = mix(v[i], v[i + 1], at.fract());
            add(
                p,
                [0.014 * a.cos(), 0.014 * a.sin(), 0.014 * (a * 2.0).sin()],
            )
        })
    };
    Some(match style {
        "globe" => (Box::new(|u, v| mul(globe(u, v), 1.35)), 30.0, 17.0, 0.5),
        "gem" => (
            Box::new(|u, v| {
                let p = globe(u, v);
                let l = p.iter().map(|x| x.abs()).sum::<f32>();
                [p[0] / l * 1.35, p[1] / l * 1.75, p[2] / l * 1.35]
            }),
            16.0,
            18.0,
            0.45,
        ),
        "torus" => {
            let k = many(3.0);
            (
                Box::new(move |u, v| {
                    let (a, b) = (TAU * u, TAU * (v + u * k));
                    let r = 1.12 + 0.46 * b.cos();
                    [r * a.cos(), 0.46 * b.sin(), r * a.sin()]
                }),
                64.0,
                12.0,
                0.5,
            )
        }
        "knot" => {
            let q = 2.0 * (2.0 * folds).round().max(1.0) + 1.0;
            (
                Box::new(move |u, v| {
                    let c = |u: f32| {
                        let t = TAU * u;
                        let r = 1.05 + 0.45 * (q * t).cos();
                        [
                            r * (2.0 * t).cos(),
                            0.55 * (q * t).sin(),
                            r * (2.0 * t).sin(),
                        ]
                    };
                    tube(c, u, v, 0.13)
                }),
                190.0,
                7.0,
                0.4,
            )
        }
        "lissajous" => (
            Box::new(|u, v| {
                let c = |u: f32| {
                    let t = TAU * u;
                    [
                        1.45 * (3.0 * t).sin(),
                        1.25 * (4.0 * t + 0.5).sin(),
                        1.45 * (5.0 * t).cos(),
                    ]
                };
                tube(c, u, v, 0.035)
            }),
            400.0,
            4.0,
            0.2,
        ),
        "mobius" => {
            let k = many(1.0);
            (
                Box::new(move |u, v| {
                    let (a, w) = (TAU * u, (v - 0.5) * 1.15);
                    let r = 1.2 + w * (k * a / 2.0).cos();
                    [r * a.cos(), w * (k * a / 2.0).sin(), r * a.sin()]
                }),
                80.0,
                9.0,
                0.4,
            )
        }
        "infinity" => (
            Box::new(|u, v| {
                let c = |u: f32| {
                    let t = TAU * u;
                    let d = 1.0 + t.sin().powi(2);
                    [
                        1.85 * t.cos() / d,
                        1.85 * t.sin() * t.cos() / d,
                        0.32 * t.sin(),
                    ]
                };
                tube(c, u, v, 0.19)
            }),
            110.0,
            8.0,
            0.5,
        ),
        "shell" => (
            Box::new(move |u, v| {
                let t = u.powf(0.55);
                let (s, a, b) = ((2.7 * (t - 1.0)).exp(), TAU * 5.0 * folds * t, TAU * v);
                let r = 0.80 + 0.54 * b.cos();
                turn(
                    [
                        r * a.cos() * s,
                        (0.54 * b.sin() - 1.9) * s + 0.9,
                        r * a.sin() * s,
                    ],
                    0.5,
                    1,
                    2,
                )
            }),
            90.0,
            14.0,
            0.6,
        ),
        "heart" => (
            Box::new(|u, v| {
                let (t, w) = (TAU * u, PI * v);
                let x = 16.0 * t.sin().powi(3);
                let y = 13.0 * t.cos()
                    - 5.0 * (2.0 * t).cos()
                    - 2.0 * (3.0 * t).cos()
                    - (4.0 * t).cos();
                let s = 0.088 * w.sin().max(0.0).sqrt();
                [x * s, y * s + 0.2, 0.62 * w.cos()]
            }),
            60.0,
            13.0,
            0.45,
        ),
        "butterfly" => (
            Box::new(|u, v| {
                let t = 12.0 * PI * u;
                let r = t.cos().exp() - 2.0 * (4.0 * t).cos() - (t / 12.0).sin().powi(5);
                let s = 0.50 * (0.45 + 0.55 * v);
                let x = t.sin() * r * s;
                [x, t.cos() * r * s - 0.25, 0.6 - x.abs() * 0.75]
            }),
            900.0,
            5.0,
            0.1,
        ),
        "hourglass" => (
            Box::new(move |u, v| {
                let (a, b) = (TAU * u, TAU * u + 2.3 * folds);
                mix(
                    [1.1 * a.cos(), 1.4, 1.1 * a.sin()],
                    [1.1 * b.cos(), -1.4, 1.1 * b.sin()],
                    v,
                )
            }),
            66.0,
            15.0,
            0.75,
        ),
        "ripple" => (
            Box::new(move |u, v| {
                let (a, r) = (TAU * u, 1.95 * v.sqrt());
                [
                    r * a.cos(),
                    0.42 * (r * 8.0 * folds).cos() * (-r * 1.1).exp(),
                    r * a.sin(),
                ]
            }),
            60.0,
            44.0,
            0.3,
        ),
        "magnet" => (
            Box::new(|u, v| {
                let q = u * 3.0;
                let (a, h, l) = (
                    TAU * q.fract(),
                    PI * (0.05 + 0.9 * v),
                    0.75 + 0.55 * q.floor().min(2.0),
                );
                let r = l * h.sin().powi(2);
                [
                    r * h.sin() * a.cos(),
                    r * h.cos() * 1.5,
                    r * h.sin() * a.sin(),
                ]
            }),
            72.0,
            16.0,
            0.9,
        ),
        "jelly" => {
            let k = many(8.0);
            (
                Box::new(move |u, v| {
                    let a = TAU * u;
                    if v < 0.45 {
                        let w = v / 0.45 * PI * 0.60;
                        let r = 1.0 * w.sin() * (1.0 + 0.05 * (a * k).cos() * w.sin());
                        return [r * a.cos(), 0.55 + 0.75 * w.cos(), r * a.sin()];
                    }
                    let w = (v - 0.45) / 0.55;
                    let r = 0.80 - 0.45 * w + 0.10 * (w * 9.0 + a * 3.0).sin();
                    let b = a + 0.5 * (w * 5.0 + a).sin();
                    [
                        r * b.cos(),
                        0.32 - 2.0 * w * (0.72 + 0.28 * (a * k / 2.0).cos()),
                        r * b.sin(),
                    ]
                }),
                44.0,
                20.0,
                0.85,
            )
        }
        "tornado" => (
            Box::new(move |u, v| {
                let r = 0.09 + 1.35 * v.powf(1.9);
                let a = TAU * (u + v * 1.3 * folds);
                [
                    r * a.cos() + 0.24 * (v * 4.6).sin(),
                    -1.35 + 2.6 * v,
                    r * a.sin() + 0.16 * (v * 3.7).cos(),
                ]
            }),
            26.0,
            34.0,
            0.65,
        ),
        "urchin" => {
            let m = many(5.0);
            (
                Box::new(move |u, v| {
                    let (a, h) = (TAU * u - PI, PI * (v - 0.5));
                    let r = lens(a, m, 0.36);
                    [
                        1.7 * r * a.cos() * h.cos(),
                        0.62 * r * (1.3 - 0.8 * r) * h.sin(),
                        1.7 * r * a.sin() * h.cos(),
                    ]
                }),
                120.0,
                18.0,
                0.35,
            )
        }
        "hypercube" => (Box::new(hyper), 4000.0, 3.0, 0.0),
        "lorenz" => (
            path(
                drift(
                    |[x, y, z]| [10.0 * (y - x), x * (27.0 - z) - y, x * y - 2.7 * z],
                    [1.0, 1.0, 20.0],
                    0.006,
                )
                .into_iter()
                .map(|p| [p[0], p[2], p[1]])
                .collect(),
            ),
            4000.0,
            3.0,
            0.0,
        ),
        "aizawa" => (
            path(
                drift(
                    |[x, y, z]| {
                        [
                            (z - 0.7) * x - 3.5 * y,
                            3.5 * x + (z - 0.7) * y,
                            0.6 + 0.95 * z - z.powi(3) / 3.0 - (x * x + y * y) * (1.0 + 0.25 * z)
                                + 0.1 * z * x.powi(3),
                        ]
                    },
                    [0.1, 0.0, 0.0],
                    0.014,
                )
                .into_iter()
                .map(|p| [p[0], p[2], p[1]])
                .collect(),
            ),
            4000.0,
            3.0,
            0.0,
        ),
        "halvorsen" => {
            let f = |a: f32, b: f32, c: f32| -1.4 * a - 4.0 * b - 4.0 * c - b * b;
            (
                path(drift(
                    move |[x, y, z]| [f(x, y, z), f(y, z, x), f(z, x, y)],
                    [-1.48, -1.51, 2.04],
                    0.006,
                )),
                4000.0,
                3.0,
                0.0,
            )
        }
        _ => return None,
    })
}

/// Where a file is. `gs` holds the files of every subject, the best connected first.
#[allow(clippy::too_many_arguments)]
pub(crate) fn form<'a>(
    g: &'a Graph,
    gs: Vec<Vec<usize>>,
    age: Vec<f32>,
    style: &str,
    flat: bool,
    folds: f32,
    lines: &mut Lines,
) -> Option<Form<'a>> {
    let (n, m) = (g.nodes.len(), gs.len().max(1));
    let all = gs.iter().map(|v| v.len()).sum::<usize>().max(1);
    // Subject, place in it, and place among all documents.
    let mut at = vec![(0usize, 0usize, 0usize); n];
    let mut o = 0;
    for (c, v) in gs.iter().enumerate() {
        for (k, &i) in v.iter().enumerate() {
            at[i] = (c, k, o);
            o += 1;
        }
    }
    let size: Vec<f32> = gs.iter().map(|v| v.len() as f32).collect();
    if let Some((f, cols, rows, share)) = surface(style, folds) {
        // Few files would be lost on many lines, so there are only as many lines as they can draw.
        let few = (all as f32 / 2400.0).sqrt().clamp(0.18, 1.0);
        let (cols, rows) = ((cols * few).round().max(5.0), (rows * few).round().max(2.0));
        let style = style.to_string();
        return Some(Box::new(move |i, id, outline| {
            let (c, k, o) = at[i];
            // Every subject has a stretch of its own.
            let mut u = ((o - k) as f32 + unit(id, 3) * size[c]) / all as f32;
            let mut v = unit(id, 4);
            let full = (k as f32 + 0.5) / size[c] * all as f32 / OUTER;
            if outline && full < 0.68 {
                if unit(id, 2) < share {
                    u = (u * cols).round() / cols;
                } else {
                    v = (v * rows).round() / rows;
                }
            }
            let (u, v) = (u.rem_euclid(1.0), v.clamp(0.0, 1.0));
            let p = f(u, v);
            match across(&style, u, v) {
                Some((x, y)) if !outline => mix(p, f(x, y), 0.5 - 0.5 * unit(id, 5).sqrt()),
                None if !outline => add(p, puff(id, 5, 0.035)),
                _ => p,
            }
        }));
    }
    let most = g
        .nodes
        .iter()
        .filter(|x| x.id > 0)
        .map(|x| x.degree)
        .max()
        .unwrap_or(1)
        .max(1) as f32;
    let strong = move |i: usize| (g.nodes[i].degree as f32 / most).sqrt();
    Some(match style {
        // A crystal of documents. The layers are subjects.
        "lattice" => {
            let side = ((all as f32 * 2.7).cbrt() + 1.5)
                .min(16.0)
                .max((all as f32).cbrt());
            let side = side.ceil().max(2.0) as usize;
            let step = 2.3 / (side - 1) as f32;
            let cell = move |k: usize| [k % side, k / side / side, k / side % side];
            // Edges first, then the faces, then the inside.
            let rank = |k: usize| {
                let out = |x: &usize| *x == 0 || *x == side - 1;
                (
                    3 - cell(k).iter().filter(|x| out(x)).count().min(2),
                    unit(k as i64, 3),
                )
            };
            let mut open: Vec<usize> = (0..side * side * side).collect();
            open.sort_by(|a, b| rank(*a).partial_cmp(&rank(*b)).unwrap());
            open.truncate(all);
            open.sort_unstable_by_key(|&k| (cell(k)[1], k));
            Box::new(move |i, _, _| cell(open[at[i].2]).map(|x| x as f32 * step - 1.15))
        }
        // Every document is a seed on its own stalk, as far out as it is well connected.
        "dandelion" => Box::new(move |i, id, speck| {
            let p = mul(on_ball(at[i].2 as f32, all), 1.05 + 0.65 * strong(i));
            // The head of seeds first, then the stalks they stand on.
            if speck {
                p
            } else {
                mul(p, unit(id, 3))
            }
        }),
        // A tree: subjects are its branches, documents the leaves.
        "oak" => {
            let crown: Vec<(P, f32)> = size
                .iter()
                .enumerate()
                .map(|(c, s)| {
                    let q = on_ball(c as f32, m);
                    (
                        [q[0] * 0.95, 0.62 + q[1] * 0.62, q[2] * 0.95],
                        0.28 + 0.62 * (s / all as f32).sqrt(),
                    )
                })
                .collect();
            Box::new(move |i, id, speck| {
                let (c, _, _) = at[i];
                let (mid, r) = crown[c];
                let deep = if speck { 1.0 } else { unit(id, 40).cbrt() };
                let leaf = add(
                    mid,
                    mul(on_ball(at[i].1 as f32, size[c] as usize), r * deep),
                );
                if unit(id, 2) < if speck { 0.42 } else { 0.25 } {
                    // From the root along the trunk and the branch to the leaf.
                    let t = unit(id, 3);
                    let fork = [mid[0] * 0.12, -0.45, mid[2] * 0.12];
                    let (a, b, d) = ([0.0, -1.75, 0.0], fork, mid);
                    let (q, thick) = if t < 0.30 {
                        (mix(a, b, t / 0.30), 0.15 - 0.22 * t)
                    } else if t < 0.68 {
                        let s = (t - 0.30) / 0.38;
                        (
                            mix(
                                mix(b, [mid[0] * 0.3, 0.1, mid[2] * 0.3], s),
                                mix([mid[0] * 0.3, 0.1, mid[2] * 0.3], d, s),
                                s,
                            ),
                            0.075 - 0.05 * s,
                        )
                    } else {
                        (mix(d, leaf, (t - 0.68) / 0.32), 0.012)
                    };
                    let root = if t < 0.08 {
                        1.0 + 12.0 * (0.08 - t)
                    } else {
                        1.0
                    };
                    return add(
                        q,
                        [
                            nz(id, 5) * thick * root,
                            nz(id, 6) * 0.01,
                            nz(id, 7) * thick * root,
                        ],
                    );
                }
                leaf
            })
        }
        // Subjects are knots in a web, held together by threads of light.
        "web" => {
            let mid: Vec<P> = (0..m)
                .map(|c| mul(on_ball(c as f32, m), 0.75 + 0.85 * unit(c as i64 + 1, 3)))
                .collect();
            let near: Vec<Vec<usize>> = mid
                .iter()
                .map(|a| {
                    let far = |b: &P| (0..3).map(|k| (a[k] - b[k]).powi(2)).sum::<f32>();
                    let mut l: Vec<usize> = (0..m).collect();
                    l.sort_by(|&x, &y| far(&mid[x]).total_cmp(&far(&mid[y])));
                    l.into_iter().skip(1).take(4).collect()
                })
                .collect();
            Box::new(move |i, id, speck| {
                let c = at[i].0;
                let k = unit(id, 2);
                if near[c].is_empty() || k > if speck { 0.78 } else { 0.5 } {
                    let r = 0.10 + 0.45 * (size[c] / all as f32).sqrt();
                    return add(mid[c], puff(id, 5, r));
                }
                let to = near[c][(unit(id, 3) * near[c].len() as f32) as usize % near[c].len()];
                let (lo, hi) = (c.min(to), c.max(to));
                let t = unit(id, 4).powf(1.4);
                // Both ends agree on how a thread sags.
                let sag = mul(puff((lo * 97 + hi) as i64, 50, 0.42), (t * PI).sin());
                let wave = mul(
                    puff((lo * 97 + hi) as i64, 60, 0.12),
                    (t * if c == lo { TAU } else { -TAU }).sin(),
                );
                add(
                    add(add(mix(mid[c], mid[to], t), sag), wave),
                    puff(id, 5, 0.012 + 0.09 * (t - 0.5).powi(2)),
                )
            })
        }
        // One comet per subject. Its best connected document leads and the rest are the tail.
        "comets" => Box::new(move |i, id, speck| {
            let (c, k, _) = at[i];
            let mut t = ((k as f32 + 0.5) / size[c]).powf(1.3);
            if !speck {
                t = (t * unit(id, 2).powf(0.6) + 0.03 * unit(id, 3)).min(1.0);
            }
            let (q, r) = (
                c as i64 + 1,
                0.42 + 1.45 * ((c as f32 + 0.5) / m as f32).sqrt(),
            );
            let a = c as f32 * 2.4 - t * 1.9 / r.sqrt();
            let wide = 0.012 + 0.17 * t;
            let p = [
                (r + nz(id, 4) * wide) * a.cos(),
                nz(id, 5) * wide,
                (r + nz(id, 6) * wide) * a.sin(),
            ];
            turn(turn(p, nz(q, 3) * 0.7, 0, 1), nz(q, 4) * 0.7, 2, 1)
        }),
        // Two galaxies running into each other. Subjects go to one or the other.
        "collision" => Box::new(move |i, id, speck| {
            let (c, k, _) = at[i];
            let s = if c % 2 == 0 { 1.0 } else { -1.0 };
            let mut r = 0.05 + 1.0 * ((k as f32 + 0.5) / size[c]).powf(0.62);
            // Two arms for each galaxy, whatever the subjects are, around a round and bright middle.
            let mut a = (k % 2) as f32 * PI + nz(id, 3) * (0.30 + 0.9 * (-r * 4.0).exp());
            if speck {
                if unit(id, 2) > 0.58 {
                    r = 0.30 * unit(id, 3).sqrt() * if unit(id, 6) < 0.45 { 0.6 } else { 3.0 };
                    a = unit(id, 4) * TAU;
                } else if unit(id, 2) < 0.08 {
                    // The bridge of stars torn out between them.
                    let t = unit(id, 3);
                    let arch = (t * PI).sin();
                    return add(
                        [(0.72 - 1.44 * t) * s, 0.30 * arch * s, 0.45 * arch],
                        puff(id, 5, 0.03 + 0.05 * arch),
                    );
                }
                r = (r + nz(id, 3) * 0.12).abs().max(0.02);
                a += nz(id, 4) * 0.22;
            }
            a += 3.4 * (1.0 + 3.0 * r).ln();
            let far = 1.0 + 0.5 * (r - 0.75).max(0.0) * (a.cos() + 1.0);
            let p = [
                r * far * a.cos(),
                nz(id, 5) * (0.02 + 0.10 * (-r * 5.0).exp()),
                r * far * a.sin(),
            ];
            let p = if s > 0.0 {
                turn(p, 0.35, 1, 2)
            } else {
                turn(turn(p, 0.30, 0, 1), 0.12, 1, 2)
            };
            add(p, [0.92 * s, 0.14 * s, 0.0])
        }),
        // Light trapped around nothing. The newest documents are the closest to falling in.
        "hole" => Box::new(move |i, id, _| {
            // The rings it falls through, as many as there are files to draw them.
            let ring = (0.55 / (all as f32).sqrt()).max(0.020);
            let r = 0.66 + 1.35 * (1.0 - age[i]).powf(1.25) + nz(id, 6) * 0.06;
            let r = (r / ring).round() * ring + nz(id, 5) * 0.003;
            let a = unit(id, 4) * TAU;
            turn(
                [r * a.cos(), nz(id, 8) * 0.012 * r, r * a.sin()],
                0.10,
                0,
                1,
            )
        }),
        // A dead star that still turns: the best connected are its crust, the rest ride its magnetic field.
        "pulsar" => {
            let crust = (all / 4).max(1);
            let mut order: Vec<usize> = gs.iter().flatten().copied().collect();
            order.sort_by_key(|&i| (std::cmp::Reverse(g.nodes[i].degree), g.nodes[i].id));
            let mut core = vec![usize::MAX; n];
            order
                .iter()
                .take(crust)
                .enumerate()
                .for_each(|(k, &i)| core[i] = k);
            Box::new(move |i, id, speck| {
                let k = unit(id, 2);
                let p = if core[i] >= crust && k < 0.30 {
                    let t = unit(id, 3).powf(1.3);
                    let w = 0.012 + 0.16 * t * t;
                    let y = (0.32 + 1.75 * t) * if k < 0.15 { 1.0 } else { -1.0 };
                    [nz(id, 5) * w, y, nz(id, 6) * w]
                } else if core[i] < crust {
                    let deep = if speck { 1.0 } else { unit(id, 3).cbrt() };
                    mul(on_ball(core[i] as f32, crust), 0.33 * deep)
                } else {
                    let o = at[i].2 as f32 / all as f32;
                    let line = (o * 27.0).floor();
                    let l = 0.95 + 0.45 * (line % 3.0);
                    let a = line * TAU / 27.0 + if speck { 0.0 } else { nz(id, 5) * 0.10 };
                    let h = PI * (0.12 + 0.76 * unit(id, 4));
                    let r = l * h.sin().powi(2);
                    [
                        r * h.sin() * a.cos(),
                        r * h.cos() * 1.25,
                        r * h.sin() * a.sin(),
                    ]
                };
                turn(p, 0.42, 0, 1)
            })
        }
        // Every subject is a planet on its own path, as large as what it holds.
        "orrery" => Box::new(move |i, id, speck| {
            let (c, k, _) = at[i];
            let r = 0.42 + 1.55 * (c as f32 + 0.5) / m as f32;
            let a = c as f32 * 2.4;
            let big =
                (0.04 + 0.27 * (size[c] / all as f32).sqrt()).min(0.62 / (m as f32).sqrt() + 0.05);
            let lean = nz(c as i64 + 1, 3) * 0.16;
            let q = unit(id, 2);
            if k > 5 && q < 0.05 {
                return mul(norm(puff(id, 3, 1.0)), 0.13 + 0.05 * unit(id, 9).powi(3));
            }
            let mid = [r * a.cos(), 0.0, r * a.sin()];
            let p = if k > 5 && q < 0.30 {
                let b = a - TAU * unit(id, 3).powf(1.5);
                [r * b.cos(), 0.0, r * b.sin()]
            } else if k > 5 && q < 0.44 {
                let b = TAU * unit(id, 3);
                let w = big * (1.55 + 0.35 * (unit(id, 4) * 4.0).floor() / 4.0);
                add(
                    mid,
                    turn([w * b.cos(), 0.0, w * b.sin()], 0.5 + c as f32, 0, 1),
                )
            } else {
                let deep = if speck { 1.0 } else { unit(id, 5).cbrt() };
                add(mid, mul(on_ball(k as f32, size[c] as usize), big * deep))
            };
            turn(p, lean, 0, 1)
        }),
        // Real star signs: every subject is a figure of its nine best connected documents.
        "signs" => {
            let stars: Vec<Vec<[f32; 2]>> = (0..m)
                .map(|c| {
                    let r = (1.45 / (m as f32).sqrt()).clamp(0.24, 0.62);
                    (0..9.min(size.get(c).map_or(0, |s| *s as usize)))
                        .map(|k| {
                            let s = (c * 16 + k) as i64 + 7;
                            let (q, a) = (
                                r * ((k as f32 + 0.6) / 9.0).sqrt(),
                                k as f32 * 2.4 + nz(s, 2) * 0.8,
                            );
                            [q * a.cos(), q * a.sin()]
                        })
                        .collect()
                })
                .collect();
            // Each star is joined to the nearest one before it, so a figure is always in one piece.
            let joins: Vec<Vec<usize>> = stars
                .iter()
                .map(|v| {
                    (0..v.len())
                        .map(|k| {
                            let far = |j: &usize| {
                                (v[*j][0] - v[k][0]).powi(2) + (v[*j][1] - v[k][1]).powi(2)
                            };
                            (0..k).min_by(|a, b| far(a).total_cmp(&far(b))).unwrap_or(0)
                        })
                        .collect()
                })
                .collect();
            Box::new(move |i, id, speck| {
                let (c, k, _) = at[i];
                let d = on_ball(c as f32, m);
                let e = norm(cross(d, [0.02, 1.0, 0.05]));
                let f = cross(d, e);
                let v = &stars[c];
                let put =
                    |[x, y]: [f32; 2], r: f32| mul(norm(add(d, add(mul(e, x), mul(f, y)))), r);
                if k < v.len() {
                    return put(v[k], 1.6);
                }
                let j = (unit(id, 2) * v.len() as f32) as usize % v.len();
                let (a, b, t) = (v[j], v[joins[c][j]], unit(id, 3));
                let on = [a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t];
                if speck && unit(id, 4) < 0.62 {
                    return add(put(on, 1.6), puff(id, 5, 0.004));
                }
                add(put(on, 1.6), puff(id, 5, 0.20))
            })
        }
        "calendar" | "spiral" | "weave" | "sunrise" | "portal" => {
            let up = matches!(style, "sunrise" | "weave");
            let mut own = vec![];
            let f = chart(g, &gs, &at, all, style, folds, flat, &mut own);
            let lay = move |[x, y, h]: P| match (flat, up) {
                (true, _) => [x, y, 0.0],
                (_, true) => [x, y, h],
                _ => [x, h, -y],
            };
            lines.extend(own.into_iter().map(|(p, i)| (lay(p), i)));
            // Paper shows the drawing as it is. In space it lies on the ground and rises from it.
            Box::new(move |i, id, speck| lay(f(i, id, speck)))
        }
        _ => return None,
    })
}
/// Charts of the vault's own dates and connections: across, up, and how high above the page.
#[allow(clippy::too_many_arguments)]
fn chart<'a>(
    g: &'a Graph,
    gs: &[Vec<usize>],
    at: &[(usize, usize, usize)],
    all: usize,
    style: &str,
    folds: f32,
    flat: bool,
    lines: &mut Lines,
) -> Form<'a> {
    let n = g.nodes.len();
    let mut order: Vec<f32> = at.iter().map(|x| (x.2 as f32 + 0.5) / all as f32).collect();
    let row: Vec<usize> = at.iter().map(|x| x.0).collect();
    let mut near: Vec<Vec<usize>> = vec![vec![]; n];
    if matches!(style, "weave" | "sunrise" | "portal") {
        for e in &g.edges {
            if e.a > 0 && e.b > 0 {
                let (i, j) = (g.idx[&e.a], g.idx[&e.b]);
                near[i].push(j);
                near[j].push(i);
            }
        }
    }
    if matches!(style, "portal" | "sunrise" | "weave") {
        // The best connected in the middle, the rest falling away evenly to both sides.
        let mut k = 0;
        for v in gs {
            let mut v = v.clone();
            v.sort_by_key(|&i| (std::cmp::Reverse(near[i].len()), g.nodes[i].id));
            let mut dome = std::collections::VecDeque::new();
            for (j, i) in v.into_iter().enumerate() {
                if j % 2 == 0 {
                    dome.push_back(i);
                } else {
                    dome.push_front(i);
                }
            }
            for i in dome {
                order[i] = (k as f32 + 0.5) / all as f32;
                k += 1;
            }
        }
    }
    // Day of the change, how many changed that day, and which of them this is.
    let day = |i: usize| g.nodes[i].modified.div_euclid(86_400_000);
    let mut days: BTreeMap<i64, Vec<usize>> = BTreeMap::new();
    gs.iter()
        .flatten()
        .for_each(|&i| days.entry(day(i)).or_default().push(i));
    let busy = days.values().map(|v| v.len()).max().unwrap_or(1) as f32;
    let (first, last) = (
        days.keys().next().copied().unwrap_or(0),
        days.keys().last().copied().unwrap_or(0),
    );
    let mut stack = vec![(0f32, 0f32, 0f32); n];
    let mut before = i64::MIN;
    for (d, v) in &days {
        let gap = if before == i64::MIN {
            0.0
        } else {
            (d - before) as f32
        };
        before = *d;
        for (k, &i) in v.iter().enumerate() {
            stack[i] = (
                (k as f32 + 0.5) / v.len() as f32,
                (v.len() as f32 / busy).sqrt(),
                gap,
            );
        }
    }
    match style {
        // A square for every day and a column for every week, in as many rows as fill the page best. The newest day is
        // the last one. "days" in universe.ts draws the squares and has to agree.
        "calendar" => {
            let week = |d: i64| (d + 3).div_euclid(7);
            let weeks = week(last) - week(first) + 1;
            let rows = ((weeks as f32 / 15.0).sqrt().round() as i64).max(1);
            let cols = ((weeks + rows - 1) / rows).max(8);
            let cell = (3.7 / cols as f32).min(2.3 / (rows * 8 - 1) as f32);
            Box::new(move |i, _, _| {
                let d = day(i);
                let nth = rows * cols - 1 - (week(last) - week(d));
                let many = days[&d].len();
                let k = (stack[i].0 * many as f32) as usize;
                // On paper they lie side by side on their day. In space they are stacked, so busy days are towers.
                let side = if flat {
                    (many as f32).sqrt().ceil() as usize
                } else {
                    2
                };
                let lie = |n: usize| 0.16 + 0.68 * (n as f32 + 0.5) / side as f32;
                let (u, v) = if many == 1 {
                    (0.5, 0.5)
                } else {
                    (lie(k % side), lie(k / side % side))
                };
                let x = (nth % cols) as f32 + u - cols as f32 / 2.0;
                let y = (d + 3).rem_euclid(7) as f32 + v + (nth / cols) as f32 * 8.0
                    - (rows * 8 - 1) as f32 / 2.0;
                let floor = (cell * 0.42).min(1.1 / (busy / 4.0));
                [x * cell, -y * cell, (k / 4) as f32 * floor + 0.012]
            })
        }
        "spiral" => {
            let span = (last - first).max(1) as f32;
            let turns = (span / 30.0 * folds).clamp(1.0, 14.0);
            let gap = 1.45 / turns;
            // Time as a line, from the first day to the last. It never crosses itself: a day further out is later.
            let on = move |t: f32, out: f32| -> P {
                let r = 0.38 + (1.45 - gap * 0.8).max(0.3) * t + if flat { out * gap } else { 0.0 };
                let a = TAU * (turns * t + 0.25);
                [
                    r * a.cos(),
                    -r * a.sin(),
                    if flat { 0.0 } else { out * 0.9 },
                ]
            };
            let steps = (turns * 90.0) as usize;
            let mut by: Vec<usize> = gs.iter().flatten().copied().collect();
            by.sort_by_key(|&i| g.nodes[i].modified);
            for s in 0..if by.is_empty() { 0 } else { steps } {
                let t = s as f32 / steps as f32;
                let i = by.partition_point(|&i| ((day(i) - first) as f32) < t * span);
                line(
                    lines,
                    by[i.min(by.len() - 1)],
                    on(t, 0.0),
                    on((s + 1) as f32 / steps as f32, 0.0),
                );
            }
            // Every day with changes stands on that line, as high as it was busy.
            for v in days.values() {
                let t = (day(v[0]) - first) as f32 / span;
                line(lines, v[0], on(t, 0.0), on(t, 0.86 * stack[v[0]].1));
            }
            Box::new(move |i, _, _| {
                let (k, tall, _) = stack[i];
                on((day(i) - first) as f32 / span, 0.86 * tall * k)
            })
        }
        // All files in one line, sorted by subject. The better connected hang the lower, and the window draws every
        // connection as an arch above.
        "weave" => {
            let most = near.iter().map(|v| v.len()).max().unwrap_or(1).max(1) as f32;
            let put = move |i: usize, y: f32| -> P { [(order[i] - 0.5) * 3.7, -0.78 - y, 0.0] };
            let deep: Vec<f32> = near
                .iter()
                .map(|v| 0.04 + 0.50 * (v.len() as f32 / most).sqrt())
                .collect();
            for &i in gs.iter().flatten() {
                line(lines, i, put(i, 0.0), put(i, deep[i]));
            }
            Box::new(move |i, _, _| put(i, deep[i]))
        }
        // A ring of files, or half of it like a sun behind the horizon. Their light falls towards the middle, the
        // further the better they are connected. When the ring is full, further files follow it inside.
        _ => {
            let half = style == "sunrise";
            let m = gs.len().max(1);
            let whole = if half { PI } else { TAU };
            let gap = 0.03f32.min(whole * 0.2 / m as f32);
            let (r, low) = if half { (1.9, -0.9) } else { (1.42, 0.0) };
            let at = at.to_vec();
            let size: Vec<f32> = gs.iter().map(|v| v.len() as f32).collect();
            let full = move |i: usize| (at[i].1 as f32 + 0.5) / size[at[i].0] * all as f32;
            let angle = move |i: usize| {
                let a = order[i] * (whole - gap * m as f32) + gap * (row[i] as f32 + 0.5);
                if half {
                    PI - a
                } else {
                    a
                }
            };
            // The way of light from the ring (0) to the middle (1).
            let way = move |a: f32, q: f32| -> P {
                let (d, a) = if half {
                    (r * (1.0 - 0.94 * q), a)
                } else {
                    (r * (1.0 - q).sqrt(), a + 2.3 * q.powf(1.4))
                };
                [d * a.cos(), low + d * a.sin(), 0.0]
            };
            let most = near.iter().map(|v| v.len()).max().unwrap_or(1).max(1) as f32;
            let on: Vec<usize> = gs
                .iter()
                .flatten()
                .copied()
                .filter(|&i| full(i) < 1400.0)
                .collect();
            for &i in on.iter().step_by(on.len().div_ceil(520).max(1)) {
                let deep = 0.30 + 0.68 * (near[i].len() as f32 / most).powf(0.4);
                let steps = if half { 1 } else { 16 };
                let p: Vec<P> = (0..=steps)
                    .map(|k| way(angle(i), deep * k as f32 / steps as f32))
                    .collect();
                trace(lines, i, &p);
            }
            Box::new(move |i, id, _| {
                if full(i) < 1400.0 {
                    return way(angle(i), 0.0);
                }
                let q = unit(id, 2);
                let mut p = way(
                    angle(i),
                    if half {
                        1.0 - q.sqrt()
                    } else {
                        0.03 + 0.97 * q
                    },
                );
                p[2] = nz(id, 3) * 0.004;
                p
            })
        }
    }
}
