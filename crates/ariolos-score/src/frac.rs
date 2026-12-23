//! Exact rational lengths in whole notes, for the printer.
//!
//! Checked `i128` arithmetic: an operation that would overflow returns `None`, which the
//! printer reports as `PrintError::Overflow` instead of wrapping or panicking.

use std::cmp::Ordering;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Frac {
    n: i128,
    d: i128,
}

fn gcd(mut a: i128, mut b: i128) -> i128 {
    a = a.abs();
    b = b.abs();
    while b != 0 {
        (a, b) = (b, a % b);
    }
    a
}

impl Frac {
    pub const ZERO: Frac = Frac { n: 0, d: 1 };

    /// `n/d` in lowest terms; `None` for a zero denominator or an overflowing sign flip.
    pub fn new(n: i128, d: i128) -> Option<Frac> {
        if d == 0 || n == i128::MIN || d == i128::MIN {
            return None;
        }
        let g = gcd(n, d);
        let (mut n, mut d) = (n / g.max(1), d / g.max(1));
        if d < 0 {
            n = n.checked_neg()?;
            d = d.checked_neg()?;
        }
        Some(Frac { n, d })
    }

    pub fn int(n: i128) -> Frac {
        Frac { n, d: 1 }
    }

    /// The numerator in lowest terms.
    pub fn num(self) -> i128 {
        self.n
    }

    /// The denominator in lowest terms, above 0.
    pub fn den(self) -> i128 {
        self.d
    }

    /// Approximate the rational value for display coordinates.
    pub fn to_f64(self) -> f64 {
        self.n as f64 / self.d as f64
    }

    pub fn is_zero(&self) -> bool {
        self.n == 0
    }

    pub fn checked_add(self, other: Frac) -> Option<Frac> {
        let g = gcd(self.d, other.d);
        let left = self.n.checked_mul(other.d / g)?;
        let right = other.n.checked_mul(self.d / g)?;
        Frac::new(left.checked_add(right)?, (self.d / g).checked_mul(other.d)?)
    }

    pub fn checked_mul(self, other: Frac) -> Option<Frac> {
        // Cross-reduce first so products of reduced operands stay as small as possible.
        let g1 = gcd(self.n, other.d).max(1);
        let g2 = gcd(other.n, self.d).max(1);
        Frac::new(
            (self.n / g1).checked_mul(other.n / g2)?,
            (self.d / g2).checked_mul(other.d / g1)?,
        )
    }
}

fn compare(an: i128, ad: i128, bn: i128, bd: i128) -> Ordering {
    // Continued-fraction comparison of an/ad and bn/bd (positive denominators): never overflows.
    let (qa, ra) = (an.div_euclid(ad), an.rem_euclid(ad));
    let (qb, rb) = (bn.div_euclid(bd), bn.rem_euclid(bd));
    if qa != qb {
        return qa.cmp(&qb);
    }
    match (ra == 0, rb == 0) {
        (true, true) => Ordering::Equal,
        (true, false) => Ordering::Less,
        (false, true) => Ordering::Greater,
        (false, false) => compare(bd, rb, ad, ra),
    }
}

impl Ord for Frac {
    fn cmp(&self, other: &Self) -> Ordering {
        compare(self.n, self.d, other.n, other.d)
    }
}

impl PartialOrd for Frac {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reduces_and_orders() {
        assert_eq!(Frac::new(2, 4), Frac::new(1, 2));
        assert_eq!(Frac::new(1, -2), Frac::new(-1, 2));
        assert!(Frac::new(1, 3).unwrap() < Frac::new(1, 2).unwrap());
        assert!(Frac::new(7, 8).unwrap() > Frac::new(3, 4).unwrap());
        assert_eq!(Frac::new(1, 0), None);
    }

    #[test]
    fn arithmetic_is_exact() {
        let third = Frac::new(1, 3).unwrap();
        let sixth = Frac::new(1, 6).unwrap();
        assert_eq!(third.checked_add(sixth), Frac::new(1, 2));
        assert_eq!(third.checked_mul(Frac::int(3)), Some(Frac::int(1)));
    }

    #[test]
    fn overflow_is_reported() {
        let big = Frac::new(i128::MAX, 1).unwrap();
        assert_eq!(big.checked_add(big), None);
        assert_eq!(big.checked_mul(big), None);
        let tiny = Frac::new(1, i128::MAX).unwrap();
        assert!(tiny < Frac::new(1, i128::MAX - 1).unwrap());
    }
}
