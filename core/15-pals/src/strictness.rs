//! The strictness floor rule: how a Pal's strictness and the
//! permission ladder rung in force combine into the effective
//! strictness a Pal carries.
//!
//! The ladder scale is the shell's `UiSettings` scale: 0 Confirm
//! everything, 1 Confirm risky, 2 Full auto, 3 Full access. The
//! plan's rule: a Pal's strictness is a floor it can raise, never
//! a way past the ladder, and the rung in force is the stricter
//! of the ladder setting and the Pal. The plan's own cases pin
//! what that means in numbers: raise (0,2) gives 2, no lower
//! (2,0) gives 2, so the effective value is the MAXIMUM of the
//! two rungs, with one carve-out: a Pal at 3 (Full access) takes
//! effect only when the ladder itself is 3. When the Pal is 3
//! and the ladder is below 3, the result is the ladder rung, so
//! a Pal switch alone can never grant Full access.
//!
//! Strictness is a floor the run's approval rung now takes,
//! and it can only raise the rung, never loosen past the
//! ladder.

/// The lowest rung on the ladder scale.
pub const RUNG_MIN: i64 = 0;
/// The highest rung on the ladder scale (Full access).
pub const RUNG_MAX: i64 = 3;
/// The Full access rung.
pub const RUNG_FULL_ACCESS: i64 = 3;

/// Whether `rung` is a real rung on the ladder scale.
pub fn valid_rung(rung: i64) -> bool {
    (RUNG_MIN..=RUNG_MAX).contains(&rung)
}

/// The effective strictness for a Pal: the stricter of the
/// ladder rung and the Pal's strictness, per the plan's rule
/// (the maximum of the two numbers), except that a Pal carrying
/// Full access (3) takes effect only when the ladder itself is
/// set to Full access; below that, the ladder rung stands.
///
/// Out-of-range inputs are clamped onto the scale first, so a
/// corrupt stored value can never push the result off the
/// ladder. Never panics.
pub fn effective_strictness(ladder: i64, pal: i64) -> i64 {
    let ladder = ladder.clamp(RUNG_MIN, RUNG_MAX);
    let pal = pal.clamp(RUNG_MIN, RUNG_MAX);
    if pal == RUNG_FULL_ACCESS && ladder < RUNG_FULL_ACCESS {
        return ladder;
    }
    ladder.max(pal)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pal_raises_the_floor() {
        // (ladder 0, pal 2) -> 2: the Pal raises the rung.
        assert_eq!(effective_strictness(0, 2), 2);
    }

    #[test]
    fn pal_never_lowers_the_floor() {
        // (ladder 2, pal 0) -> 2: a looser Pal changes nothing.
        assert_eq!(effective_strictness(2, 0), 2);
    }

    #[test]
    fn full_access_pal_needs_the_ladder_at_full_access() {
        // (ladder 1, pal 3) -> 1: the carve-out. A Pal switch
        // alone never grants Full access.
        assert_eq!(effective_strictness(1, 3), 1);
        assert_eq!(effective_strictness(0, 3), 0);
        assert_eq!(effective_strictness(2, 3), 2);
    }

    #[test]
    fn full_access_allowed_when_ladder_is_full_access() {
        // (ladder 3, pal 3) -> 3.
        assert_eq!(effective_strictness(3, 3), 3);
    }

    #[test]
    fn equal_rungs_stay() {
        for rung in RUNG_MIN..=RUNG_MAX {
            assert_eq!(effective_strictness(rung, rung), rung);
        }
    }

    #[test]
    fn out_of_range_inputs_clamp_onto_the_scale() {
        assert_eq!(effective_strictness(-1, 99), 0);
        assert_eq!(effective_strictness(99, -1), 3);
        assert!(valid_rung(0) && valid_rung(3));
        assert!(!valid_rung(-1) && !valid_rung(4));
    }
}
