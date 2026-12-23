//! Exact rational time in whole notes with checked `i128` arithmetic.
//!
//! Every operation that would overflow returns `ExportError::limit`, so absurd tuplet or scale
//! factors end the export with a stable error instead of wrapping or panicking.

use std::cmp::Ordering;
use std::fmt;

use crate::error::{ExportError, R};

#[derive(Clone, Copy, PartialEq, Eq, Hash)]
pub struct Q {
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

fn overflow() -> ExportError {
    ExportError::limit("note lengths overflow exact arithmetic")
}

// Checked arithmetic returning a result, not the operator traits.
#[allow(clippy::should_implement_trait)]
impl Q {
    pub const ZERO: Q = Q { n: 0, d: 1 };
    pub const ONE: Q = Q { n: 1, d: 1 };

    pub fn new(n: i128, d: i128) -> R<Q> {
        if d == 0 || n == i128::MIN || d == i128::MIN {
            return Err(overflow());
        }
        let g = gcd(n, d).max(1);
        let (mut n, mut d) = (n / g, d / g);
        if d < 0 {
            n = -n;
            d = -d;
        }
        Ok(Q { n, d })
    }

    pub fn int(n: i64) -> Q {
        Q {
            n: i128::from(n),
            d: 1,
        }
    }

    pub fn num(self) -> i128 {
        self.n
    }

    pub fn den(self) -> i128 {
        self.d
    }

    pub fn is_zero(self) -> bool {
        self.n == 0
    }

    pub fn is_neg(self) -> bool {
        self.n < 0
    }

    pub fn add(self, o: Q) -> R<Q> {
        let g = gcd(self.d, o.d).max(1);
        let a = self.n.checked_mul(o.d / g).ok_or_else(overflow)?;
        let b = o.n.checked_mul(self.d / g).ok_or_else(overflow)?;
        let d = (self.d / g).checked_mul(o.d).ok_or_else(overflow)?;
        Q::new(a.checked_add(b).ok_or_else(overflow)?, d)
    }

    pub fn sub(self, o: Q) -> R<Q> {
        self.add(Q { n: -o.n, d: o.d })
    }

    pub fn mul(self, o: Q) -> R<Q> {
        let g1 = gcd(self.n, o.d).max(1);
        let g2 = gcd(o.n, self.d).max(1);
        let n = (self.n / g1).checked_mul(o.n / g2).ok_or_else(overflow)?;
        let d = (self.d / g2).checked_mul(o.d / g1).ok_or_else(overflow)?;
        Q::new(n, d)
    }

    pub fn div(self, o: Q) -> R<Q> {
        if o.n == 0 {
            return Err(overflow());
        }
        self.mul(Q { n: o.d, d: o.n })
    }

    pub fn min(self, o: Q) -> Q {
        if o < self {
            o
        } else {
            self
        }
    }

    pub fn max(self, o: Q) -> Q {
        if o > self {
            o
        } else {
            self
        }
    }

    /// Floor of the quotient `self / o` (both positive in practice).
    pub fn floor_div(self, o: Q) -> R<i128> {
        let q = self.div(o)?;
        Ok(q.n.div_euclid(q.d))
    }
}

fn compare(an: i128, ad: i128, bn: i128, bd: i128) -> Ordering {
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

impl Default for Q {
    fn default() -> Q {
        Q::ZERO
    }
}

impl Ord for Q {
    fn cmp(&self, other: &Self) -> Ordering {
        if self.d == other.d {
            return self.n.cmp(&other.n);
        }
        // Real scores stay far inside this range; the long way is for the others.
        if let (Some(a), Some(b)) = (self.n.checked_mul(other.d), other.n.checked_mul(self.d)) {
            return a.cmp(&b);
        }
        compare(self.n, self.d, other.n, other.d)
    }
}

impl PartialOrd for Q {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

impl fmt::Debug for Q {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}/{}", self.n, self.d)
    }
}

pub fn lcm(a: i128, b: i128) -> R<i128> {
    let g = gcd(a, b).max(1);
    (a / g).checked_mul(b).ok_or_else(overflow)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn exact_and_ordered() {
        let third = Q::new(1, 3).unwrap();
        let sixth = Q::new(1, 6).unwrap();
        assert_eq!(third.add(sixth).unwrap(), Q::new(1, 2).unwrap());
        assert_eq!(
            third.sub(third.mul(Q::int(2)).unwrap()).unwrap(),
            Q::new(-1, 3).unwrap()
        );
        assert!(sixth < third);
        assert_eq!(Q::new(7, 2).unwrap().floor_div(Q::ONE).unwrap(), 3);
    }

    #[test]
    fn the_quick_comparison_agrees_with_the_exact_one() {
        let big = i128::MAX / 3;
        let numbers = [-big, -7, -1, 0, 1, 2, 5, 96, big - 1, big];
        let mut all = Vec::new();
        for n in numbers {
            for d in [1, 2, 3, 7, 64, big - 2, big] {
                all.push(Q::new(n, d).unwrap());
            }
        }
        for a in &all {
            for b in &all {
                assert_eq!(a.cmp(b), compare(a.n, a.d, b.n, b.d), "{a:?} and {b:?}");
            }
        }
    }

    #[test]
    fn overflow_is_an_error() {
        let big = Q::new(i128::MAX, 1).unwrap();
        assert!(big.add(big).is_err());
        assert!(big.mul(big).is_err());
        assert!(Q::ONE.div(Q::ZERO).is_err());
    }
}
