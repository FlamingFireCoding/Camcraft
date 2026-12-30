//! #10017: exact-span regressions for `swept_cyl_span` — the #9812
//! counterexample, a 201-sample sweep across all three lean groups, and a
//! pin separating `Reading::Exact` from `Reading::Inner`.
//! Provenance: issue #10017.

use super::*;

fn normalize(v: [f64; 3]) -> [f64; 3] {
    let n = (v[0] * v[0] + v[1] * v[1] + v[2] * v[2]).sqrt();
    [v[0] / n, v[1] / n, v[2] / n]
}

fn sampled_span(p0: Point3, p1: Point3, a: [f64; 3], s0: f64, s1: f64, r: f64, q: Point2, n: usize) -> Option<(f64, f64)> {
    let (vx, vy, vz) = (p1.x - p0.x, p1.y - p0.y, p1.z - p0.z);
    let (mut lo, mut hi) = (f64::INFINITY, f64::NEG_INFINITY);
    for i in 0..n {
        let t = i as f64 / (n - 1) as f64;
        if let Some((u_lo, u_hi)) = line_span(&a, s0, r, s1 - s0, q.x - (p0.x + t * vx), q.y - (p0.y + t * vy)) {
            lo = lo.min(p0.z + t * vz + u_lo);
            hi = hi.max(p0.z + t * vz + u_hi);
        }
    }
    (lo <= hi && lo.is_finite() && hi.is_finite()).then_some((lo, hi))
}

#[test]
fn issue_10017_counterexample_starts_at_or_below_26_768() {
    let a = [0.07295718768956955, 0.3451810586183295, -0.9356961502194814];
    let s0 = 0.6917789;
    let s1 = s0 + 6.8505481;
    let r = 15.9711924;
    let p0 = Point3::new(0.0, 0.0, 0.0);
    let p1 = Point3::new(-28.8144214, -8.3600945, 31.3161108);
    let q = Point2::new(-34.7756376, 7.7404254);

    let (lo, hi) = swept_cyl_span(p0, p1, a, s0, s1, r, q, Reading::Exact).expect("exact span");
    let (s_lo, s_hi) = sampled_span(p0, p1, a, s0, s1, r, q, 201).expect("sampled span");
    assert!(lo <= 26.769, "expected lo <= 26.769, got {lo} (hi={hi}, sampled={s_lo}..{s_hi})");
    assert!(lo <= s_lo + 1e-4 && hi >= s_hi - 1e-4, "exact {lo}..{hi} shorter than sampled {s_lo}..{s_hi}");
}

struct Rng(u64);
impl Rng {
    fn next_f64(&mut self) -> f64 {
        self.0 = self.0.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
        ((self.0 >> 11) as f64) / ((1u64 << 53) as f64)
    }
    fn range(&mut self, lo: f64, hi: f64) -> f64 {
        lo + (hi - lo) * self.next_f64()
    }
}

#[test]
fn swept_cyl_span_is_never_shorter_than_201_samples_across_lean_groups() {
    let mut rng = Rng(0x1001_7A5E_CAFE_1234);
    let tol = 1e-4;
    for (group, deg_lo, deg_hi) in [
        ("1..85 deg", 1.0, 85.0),
        ("90..178 deg", 90.0, 178.0),
        ("<0.06 deg", 0.0005, 0.059),
    ] {
        let mut checked = 0usize;
        let mut short = 0usize;
        for _ in 0..2000 {
            let theta = rng.range(deg_lo, deg_hi).to_radians();
            let phi = rng.range(0.0, std::f64::consts::TAU);
            let a = normalize([theta.sin() * phi.cos(), theta.sin() * phi.sin(), theta.cos()]);
            let s0 = rng.range(0.0, 20.0);
            let len = rng.range(1.0, 40.0);
            let r = rng.range(1.0, 25.0);
            let p0 = Point3::new(0.0, 0.0, 0.0);
            let p1 = Point3::new(rng.range(-40.0, 40.0), rng.range(-40.0, 40.0), rng.range(-40.0, 40.0));
            let q = Point2::new(rng.range(-45.0, 45.0), rng.range(-45.0, 45.0));

            let Some((s_lo, s_hi)) = sampled_span(p0, p1, a, s0, s0 + len, r, q, 201) else { continue };
            checked += 1;
            match swept_cyl_span(p0, p1, a, s0, s0 + len, r, q, Reading::Exact) {
                Some((e_lo, e_hi)) if e_lo <= s_lo + tol && e_hi >= s_hi - tol => {}
                _ => short += 1,
            }
        }
        assert!(checked > 200, "{group}: expected >200 hitting lines, got {checked}");
        assert_eq!(short, 0, "{group}: {short}/{checked} lines had exact span shorter than 201 samples");
    }
}

#[test]
fn reading_exact_finds_wider_span_than_reading_inner() {
    // Demonstrate a deterministic swept-cylinder line where the 3-point Inner
    // reading (t_lo, mid, t_hi) misses a lower/higher chord found by Exact.
    let mut rng = Rng(0xDEAD_BEEF_1001_7000);
    let mut max_gap = 0.0_f64;
    for _ in 0..2000 {
        let theta = rng.range(10.0, 80.0).to_radians();
        let phi = rng.range(0.0, std::f64::consts::TAU);
        let a = normalize([theta.sin() * phi.cos(), theta.sin() * phi.sin(), theta.cos()]);
        let s0 = rng.range(0.0, 15.0);
        let s1 = s0 + rng.range(2.0, 30.0);
        let r = rng.range(5.0, 20.0);
        let p0 = Point3::new(0.0, 0.0, 0.0);
        let p1 = Point3::new(rng.range(-40.0, 40.0), rng.range(-40.0, 40.0), rng.range(-40.0, 40.0));
        let q = Point2::new(rng.range(-45.0, 45.0), rng.range(-45.0, 45.0));
        let Some((e_lo, e_hi)) = swept_cyl_span(p0, p1, a, s0, s1, r, q, Reading::Exact) else { continue };
        let gap = match swept_cyl_span(p0, p1, a, s0, s1, r, q, Reading::Inner) {
            None => 1.0,
            Some((i_lo, i_hi)) => (i_lo - e_lo).max(e_hi - i_hi),
        };
        max_gap = max_gap.max(gap);
        if max_gap > 0.1 {
            break;
        }
    }
    assert!(max_gap > 0.1, "expected Reading::Exact to beat Reading::Inner by > 0.1 mm, got max_gap={max_gap}");
}
