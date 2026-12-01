//! Money in minor units, with checked arithmetic only.

/// An amount of money in minor units, for example cents.
///
/// The value is private, so every operation goes through checked arithmetic: an amount can never
/// silently overflow or go below zero.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Default)]
#[cfg_attr(kani, derive(kani::Arbitrary))]
pub struct Amount(u64);

impl Amount {
    /// The zero amount.
    pub const ZERO: Self = Self(0);

    /// Creates an amount from a count of minor units.
    #[must_use]
    pub const fn new(minor_units: u64) -> Self {
        Self(minor_units)
    }

    /// Returns the amount as a count of minor units.
    #[must_use]
    pub const fn minor_units(self) -> u64 {
        self.0
    }

    /// Returns `true` for the zero amount.
    #[must_use]
    pub const fn is_zero(self) -> bool {
        self.0 == 0
    }

    /// Adds two amounts, or returns `None` if the sum does not fit.
    // The contract is proved by Kani (`proofs::checked_add_contract`) and then reused, instead of
    // the body, wherever a harness says `stub_verified(Amount::checked_add)`.
    #[cfg_attr(kani, kani::ensures(|result: &Option<Amount>| match *result {
        Some(sum) => u128::from(sum.0) == u128::from(self.0) + u128::from(other.0),
        None => u128::from(self.0) + u128::from(other.0) > u128::from(u64::MAX),
    }))]
    #[must_use]
    pub fn checked_add(self, other: Self) -> Option<Self> {
        self.0.checked_add(other.0).map(Self)
    }

    /// Subtracts `other`, or returns `None` if the result would be below zero.
    #[cfg_attr(kani, kani::ensures(|result: &Option<Amount>| match *result {
        Some(difference) => u128::from(difference.0) + u128::from(other.0) == u128::from(self.0),
        None => other.0 > self.0,
    }))]
    #[must_use]
    pub fn checked_sub(self, other: Self) -> Option<Self> {
        self.0.checked_sub(other.0).map(Self)
    }
}

impl core::fmt::Display for Amount {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        write!(f, "{}", self.0)
    }
}

#[cfg(test)]
mod tests {
    use super::Amount;

    #[test]
    fn subtraction_below_zero_is_none() {
        assert_eq!(Amount::new(5).checked_sub(Amount::new(6)), None);
    }

    #[test]
    fn addition_overflow_is_none() {
        assert_eq!(Amount::new(u64::MAX).checked_add(Amount::new(1)), None);
    }

    #[test]
    fn subtraction_to_exactly_zero_is_allowed() {
        assert_eq!(
            Amount::new(7).checked_sub(Amount::new(7)),
            Some(Amount::ZERO)
        );
    }
}
