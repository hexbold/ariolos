//! `Q`: exact rational lengths and positions in whole notes.
//! i128 in lowest terms; overflow and division by zero [`bail`](crate::failure::bail)
//! (`too_large` / `bad_file`).
//!
//! The operations follow CPython's `fractions.Fraction` (`_add`, `_mul`, `_div`), whose
//! products are the reduced result's own numerator and denominator, so a result fits exactly
//! when it fits i128. Only the sum inside an addition can overflow while the reduced sum would
//! still fit; that needs values within a factor of about two of the i128 bound and bails as
//! well.

use std::cmp::Ordering;
use std::fmt;
use std::ops::{Add, AddAssign, Div, Mul, Neg, Sub, SubAssign};

use ariolos_score::model::Base;

use crate::failure::{bail, FailureCode};

/// Exact rational; denominator > 0, lowest terms (so derived `Eq`/`Hash` are value equality).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Q {
    n: i128,
    d: i128,
}

fn too_large() -> ! {
    bail(FailureCode::TooLarge, "a number in the file is too large")
}

fn ck(v: Option<i128>) -> i128 {
    match v {
        // `i128::MIN` is kept out so that negation and `abs` never overflow.
        Some(x) if x != i128::MIN => x,
        _ => too_large(),
    }
}

fn gcd(a: i128, b: i128) -> i128 {
    let (mut a, mut b) = (a.unsigned_abs(), b.unsigned_abs());
    while b != 0 {
        let t = a % b;
        a = b;
        b = t;
    }
    // Both inputs are above `i128::MIN`, so the gcd fits.
    a as i128
}

/// `a * b` as a 256-bit unsigned product `(high, low)`.
fn mul_wide(a: u128, b: u128) -> (u128, u128) {
    const MASK: u128 = (1 << 64) - 1;
    let (a1, a0) = (a >> 64, a & MASK);
    let (b1, b0) = (b >> 64, b & MASK);
    let p00 = a0 * b0;
    let p01 = a0 * b1;
    let p10 = a1 * b0;
    let p11 = a1 * b1;
    let mid = (p00 >> 64) + (p01 & MASK) + (p10 & MASK);
    let low = (p00 & MASK) | ((mid & MASK) << 64);
    let high = p11 + (p01 >> 64) + (p10 >> 64) + (mid >> 64);
    (high, low)
}

/// `n / d` correctly rounded (half to even); `n, d > 0`.
fn ratio_to_f64(n: u128, d: u128) -> f64 {
    const BITS: u32 = 66;
    let bits = |m: u128| 128 - m.leading_zeros();
    let mut m = n / d;
    let mut r = n % d;
    let mut exp: i32 = 0;
    let mut sticky = false;
    if bits(m) > BITS {
        let k = bits(m) - BITS;
        sticky = m & ((1u128 << k) - 1) != 0;
        m >>= k;
        exp += k as i32;
    }
    while bits(m) < BITS {
        // r < d <= i128::MAX, so 2r fits.
        r *= 2;
        m <<= 1;
        if r >= d {
            r -= d;
            m |= 1;
        }
        exp -= 1;
    }
    sticky |= r != 0;
    // 66 bits -> 53: drop 13, round half to even with the sticky bit.
    let low = m & ((1 << 13) - 1);
    m >>= 13;
    exp += 13;
    let half = 1u128 << 12;
    if low > half || (low == half && (sticky || m & 1 == 1)) {
        m += 1;
    }
    (m as f64) * 2f64.powi(exp)
}

impl Q {
    pub const ZERO: Q = Q { n: 0, d: 1 };
    pub const ONE: Q = Q { n: 1, d: 1 };

    /// `n / d` in lowest terms; `d == 0` bails.
    pub fn new(n: i128, d: i128) -> Q {
        if d == 0 {
            bail(FailureCode::BadFile, "a division by zero in the file");
        }
        let n = ck(Some(n));
        let d = ck(Some(d));
        let g = gcd(n, d);
        let (n, d) = (n / g, d / g);
        if d < 0 {
            Q { n: -n, d: -d }
        } else {
            Q { n, d }
        }
    }

    pub fn int(n: i128) -> Q {
        Q {
            n: ck(Some(n)),
            d: 1,
        }
    }

    pub fn numer(self) -> i128 {
        self.n
    }

    pub fn denom(self) -> i128 {
        self.d
    }

    pub fn is_zero(self) -> bool {
        self.n == 0
    }

    /// The nearest `f64`, correctly rounded.
    pub fn to_f64(self) -> f64 {
        if self.n == 0 {
            return 0.0;
        }
        let v = ratio_to_f64(self.n.unsigned_abs(), self.d as u128);
        if self.n < 0 {
            -v
        } else {
            v
        }
    }

    /// The nearest integer, half to even.
    pub fn round_half_even(self) -> i128 {
        let floor = self.n.div_euclid(self.d);
        let rem = self.n.rem_euclid(self.d);
        match rem.cmp(&(self.d - rem)) {
            Ordering::Less => floor,
            Ordering::Greater => floor + 1,
            Ordering::Equal if floor % 2 == 0 => floor,
            Ordering::Equal => floor + 1,
        }
    }
}

impl Add for Q {
    type Output = Q;
    fn add(self, o: Q) -> Q {
        let (na, da, nb, db) = (self.n, self.d, o.n, o.d);
        let g = gcd(da, db);
        if g == 1 {
            let n = ck(ck(na.checked_mul(db)).checked_add(ck(da.checked_mul(nb))));
            let d = ck(da.checked_mul(db));
            return Q { n, d };
        }
        let s = da / g;
        let t = ck(ck(na.checked_mul(db / g)).checked_add(ck(nb.checked_mul(s))));
        let g2 = gcd(t, g);
        if g2 == 1 {
            Q {
                n: t,
                d: ck(s.checked_mul(db)),
            }
        } else {
            Q {
                n: t / g2,
                d: ck(s.checked_mul(db / g2)),
            }
        }
    }
}

impl Sub for Q {
    type Output = Q;
    fn sub(self, o: Q) -> Q {
        self + (-o)
    }
}

impl Mul for Q {
    type Output = Q;
    fn mul(self, o: Q) -> Q {
        let (mut na, mut da, mut nb, mut db) = (self.n, self.d, o.n, o.d);
        let g1 = gcd(na, db);
        if g1 > 1 {
            na /= g1;
            db /= g1;
        }
        let g2 = gcd(nb, da);
        if g2 > 1 {
            nb /= g2;
            da /= g2;
        }
        Q {
            n: ck(na.checked_mul(nb)),
            d: ck(db.checked_mul(da)),
        }
    }
}

impl Div for Q {
    type Output = Q;
    fn div(self, o: Q) -> Q {
        let (mut nb, mut db) = (o.n, o.d);
        if nb == 0 {
            bail(FailureCode::BadFile, "a division by zero in the file");
        }
        let (mut na, mut da) = (self.n, self.d);
        let g1 = gcd(na, nb);
        if g1 > 1 {
            na /= g1;
            nb /= g1;
        }
        let g2 = gcd(db, da);
        if g2 > 1 {
            da /= g2;
            db /= g2;
        }
        let (n, d) = (ck(na.checked_mul(db)), ck(nb.checked_mul(da)));
        if d < 0 {
            Q { n: -n, d: -d }
        } else {
            Q { n, d }
        }
    }
}

impl Neg for Q {
    type Output = Q;
    fn neg(self) -> Q {
        Q {
            n: -self.n,
            d: self.d,
        }
    }
}

impl AddAssign for Q {
    fn add_assign(&mut self, o: Q) {
        *self = *self + o;
    }
}

impl SubAssign for Q {
    fn sub_assign(&mut self, o: Q) {
        *self = *self - o;
    }
}

impl Ord for Q {
    fn cmp(&self, o: &Q) -> Ordering {
        let (sa, sb) = (self.n.signum(), o.n.signum());
        if sa != sb {
            return sa.cmp(&sb);
        }
        if sa == 0 {
            return Ordering::Equal;
        }
        // Same sign: compare |a.n| * b.d with |b.n| * a.d exactly.
        let left = mul_wide(self.n.unsigned_abs(), o.d as u128);
        let right = mul_wide(o.n.unsigned_abs(), self.d as u128);
        let mag = left.cmp(&right);
        if sa > 0 {
            mag
        } else {
            mag.reverse()
        }
    }
}

impl PartialOrd for Q {
    fn partial_cmp(&self, o: &Q) -> Option<Ordering> {
        Some(self.cmp(o))
    }
}

/// `n/d`, or `n` for an integer: `"3/4"`, `"2"`, `"0"`, `"-1/2"`.
impl fmt::Display for Q {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        if self.d == 1 {
            write!(f, "{}", self.n)
        } else {
            write!(f, "{}/{}", self.n, self.d)
        }
    }
}

/// The length of a note value with `dots` dots, in whole notes.
pub fn dur_value(base: Base, dots: u32) -> Q {
    let v = match base {
        Base::Fraction(n) => Q::new(1, i128::from(n)),
        Base::Breve => Q::int(2),
        Base::Longa => Q::int(4),
        Base::Maxima => Q::int(8),
    };
    if dots == 0 {
        return v;
    }
    if dots > 126 {
        too_large();
    }
    // 2 - 1/2**dots = (2**(dots+1) - 1) / 2**dots, written so that dots = 126 still fits.
    let p = 1i128 << dots;
    v * Q::new(p + (p - 1), p)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn q(n: i128, d: i128) -> Q {
        Q::new(n, d)
    }

    fn fails(f: impl FnOnce() + std::panic::UnwindSafe) -> bool {
        std::panic::catch_unwind(f).is_err()
    }

    #[test]
    fn normalizes_and_prints_like_fraction() {
        assert_eq!(q(6, -8).to_string(), "-3/4");
        assert_eq!(q(0, -5).to_string(), "0");
        assert_eq!(q(4, 2).to_string(), "2");
        assert_eq!(q(-1, 2).to_string(), "-1/2");
        assert_eq!(q(0, 7), Q::ZERO);
        assert_eq!((q(1, 2).numer(), q(1, 2).denom()), (1, 2));
    }

    #[test]
    fn arithmetic() {
        assert_eq!(q(1, 6) + q(1, 3), q(1, 2));
        assert_eq!(q(1, 4) + q(1, 4), q(1, 2));
        assert_eq!(q(1, 2) - q(3, 4), q(-1, 4));
        assert_eq!(q(2, 3) * q(9, 4), q(3, 2));
        assert_eq!(Q::ZERO * q(5, 7), Q::ZERO);
        assert_eq!(q(1, 2) / q(-3, 4), q(-2, 3));
        let mut x = Q::ONE;
        x += q(1, 3);
        x -= q(2, 3);
        assert_eq!(x, q(2, 3));
        assert_eq!(-q(1, 3), q(-1, 3));
    }

    #[test]
    fn ordering_is_exact() {
        assert!(q(1, 3) < q(1, 2));
        assert!(q(-1, 2) < q(-1, 3));
        assert!(q(-1, 3) < Q::ZERO);
        let big = Q::new(i128::MAX, 3);
        let bigger = Q::new(i128::MAX, 2);
        assert!(big < bigger);
        assert!(Q::new(i128::MAX - 2, i128::MAX) < Q::new(i128::MAX - 1, i128::MAX));
        assert_eq!(q(2, 4).cmp(&q(1, 2)), Ordering::Equal);
    }

    #[test]
    fn floats_and_rounding() {
        assert_eq!(q(1, 3).to_f64(), 1.0 / 3.0);
        assert_eq!(q(-5, 2).to_f64(), -2.5);
        assert_eq!(Q::new(i128::MAX, 1).to_f64(), 1.7014118346046923e38);
        // (10**30 + 1) / 3 correctly rounded is 3.333333333333333e+29
        assert_eq!(
            Q::new(1_000_000_000_000_000_000_000_000_000_001, 3).to_f64(),
            3.333333333333333e29
        );
        // (2**60 + 1) / 2**60 rounds to 1.0 (ties stay on the even side)
        assert_eq!(Q::new((1 << 60) + 1, 1 << 60).to_f64(), 1.0);
        assert_eq!(q(1, 2).round_half_even(), 0);
        assert_eq!(q(3, 2).round_half_even(), 2);
        assert_eq!(q(-1, 2).round_half_even(), 0);
        assert_eq!(q(-3, 2).round_half_even(), -2);
        assert_eq!(q(7, 3).round_half_even(), 2);
        assert_eq!(q(-7, 3).round_half_even(), -2);
        assert_eq!(q(5, 3).round_half_even(), 2);
    }

    #[test]
    fn dur_values() {
        assert_eq!(dur_value(Base::Fraction(4), 0), q(1, 4));
        assert_eq!(dur_value(Base::Fraction(4), 1), q(3, 8));
        assert_eq!(dur_value(Base::Fraction(8), 2), q(7, 32));
        assert_eq!(dur_value(Base::Breve, 1), Q::int(3));
        assert_eq!(dur_value(Base::Maxima, 0), Q::int(8));
        assert_eq!(dur_value(Base::Fraction(1), 126), q(i128::MAX, 1 << 126));
    }

    #[test]
    fn failures_unwind() {
        assert!(fails(|| {
            Q::new(1, 0);
        }));
        assert!(fails(|| {
            let _ = Q::ONE / Q::ZERO;
        }));
        assert!(fails(|| {
            let _ = Q::int(i128::MAX) + Q::ONE;
        }));
        assert!(fails(|| {
            let _ = Q::new(1, i128::MAX) * Q::new(1, 2);
        }));
        assert!(fails(|| {
            dur_value(Base::Fraction(4), 127);
        }));
    }
}
