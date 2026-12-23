//! Exact positions and durations as fractions of a whole note (MuseScore's unit: `1/4` is a
//! quarter). Every operation is checked; an overflow refuses the score (`limit`).

use std::cmp::Ordering;
use std::fmt;

use crate::error::{Code, Refusal, R};

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub struct Frac {
    n: i64,
    d: i64,
}

fn gcd(mut a: i128, mut b: i128) -> i128 {
    a = a.abs();
    b = b.abs();
    while b != 0 {
        let t = a % b;
        a = b;
        b = t;
    }
    a
}

fn limit() -> Refusal {
    Refusal::new(Code::Limit)
}

impl Frac {
    pub const ZERO: Frac = Frac { n: 0, d: 1 };

    pub fn int(n: i64) -> Frac {
        Frac { n, d: 1 }
    }

    pub fn new(n: i64, d: i64) -> R<Frac> {
        Self::from_i128(n as i128, d as i128)
    }

    fn from_i128(n: i128, d: i128) -> R<Frac> {
        if d == 0 {
            return Err(limit());
        }
        let g = gcd(n, d).max(1);
        let (mut n, mut d) = (n / g, d / g);
        if d < 0 {
            n = -n;
            d = -d;
        }
        Ok(Frac {
            n: i64::try_from(n).map_err(|_| limit())?,
            d: i64::try_from(d).map_err(|_| limit())?,
        })
    }

    pub fn num(self) -> i64 {
        self.n
    }

    pub fn den(self) -> i64 {
        self.d
    }

    pub fn add(self, o: Frac) -> R<Frac> {
        Self::from_i128(
            self.n as i128 * o.d as i128 + o.n as i128 * self.d as i128,
            self.d as i128 * o.d as i128,
        )
    }

    pub fn sub(self, o: Frac) -> R<Frac> {
        self.add(o.neg())
    }

    pub fn mul(self, o: Frac) -> R<Frac> {
        Self::from_i128(self.n as i128 * o.n as i128, self.d as i128 * o.d as i128)
    }

    pub fn div(self, o: Frac) -> R<Frac> {
        Self::from_i128(self.n as i128 * o.d as i128, self.d as i128 * o.n as i128)
    }

    pub fn neg(self) -> Frac {
        Frac {
            n: -self.n,
            d: self.d,
        }
    }

    pub fn is_zero(self) -> bool {
        self.n == 0
    }

    pub fn is_negative(self) -> bool {
        self.n < 0
    }
}

impl Ord for Frac {
    fn cmp(&self, o: &Self) -> Ordering {
        (self.n as i128 * o.d as i128).cmp(&(o.n as i128 * self.d as i128))
    }
}

impl PartialOrd for Frac {
    fn partial_cmp(&self, o: &Self) -> Option<Ordering> {
        Some(self.cmp(o))
    }
}

/// MuseScore's spelling: `n/d`, also for whole numbers (`1/1`, `0/1`).
impl fmt::Display for Frac {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        write!(f, "{}/{}", self.n, self.d)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reduces_and_orders() {
        let a = Frac::new(2, 8).unwrap();
        assert_eq!(a, Frac::new(1, 4).unwrap());
        assert_eq!(a.to_string(), "1/4");
        assert_eq!(Frac::new(3, -6).unwrap().to_string(), "-1/2");
        assert_eq!(Frac::int(1).to_string(), "1/1");
        let b = a.add(Frac::new(1, 8).unwrap()).unwrap();
        assert_eq!(b.to_string(), "3/8");
        assert!(b > a);
        assert_eq!(b.sub(a).unwrap().to_string(), "1/8");
        assert_eq!(b.mul(Frac::new(2, 3).unwrap()).unwrap().to_string(), "1/4");
        assert_eq!(b.div(Frac::new(3, 1).unwrap()).unwrap().to_string(), "1/8");
        assert!(Frac::new(1, 0).is_err());
        assert!(Frac::new(i64::MAX, 1).unwrap().add(Frac::int(1)).is_err());
    }
}
