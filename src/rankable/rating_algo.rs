pub fn update_rating(rating_f: &i64, score_f: &f64, expected_score_f: &f64) -> i64 {
    rating_f + (((80f64) * (score_f - expected_score_f)) as i64)
}
// Formula 2 Player A (to predict the outcome of a game)
pub fn formula2_pa(rating_a: i64, rating_b: i64) -> f64 {
    let mut equation: f64 = ((rating_b - rating_a) as f64) / 400f64;
    equation = f64::powf(10f64, equation);

    equation += 1f64;
    equation = 1f64 / equation;
    to_fixed(equation, 2)
}
// Formula 2 Player B(to predict the outcome of a game)
pub fn formula2_pb(rating_a: i64, rating_b: i64) -> f64 {
    let mut equation: f64 = ((rating_a - rating_b) as f64) / 400f64;
    equation = f64::powf(10f64, equation);
    equation += 1f64;
    equation = 1f64 / equation;
    to_fixed(equation, 2)
}

// Function used to predict outcome
pub fn predict_outcome(ratings: (i64, i64)) -> (f64, f64) {
    (
        formula2_pa(ratings.0, ratings.1),
        formula2_pb(ratings.0, ratings.1),
    )
}
fn to_fixed(num: f64, precision: i32) -> f64 {
    let d: f64 = 10f64.powi(precision);
    (num * d).round() / d
}

#[cfg(test)]
mod tests {
    use super::*;

    fn close(a: f64, b: f64) -> bool {
        (a - b).abs() < 1e-9
    }

    #[test]
    fn to_fixed_rounds_to_two_decimals() {
        // Bug #1: should round to the nearest 0.01.
        // 0.386863 -> 0.39 (NOT 0.375, the nearest 1/40 the buggy code produces)
        assert!(close(to_fixed(0.386863, 2), 0.39));
        // 0.123 -> 0.12 (NOT 0.125)
        assert!(close(to_fixed(0.123, 2), 0.12));
        // 0.5 is exact under either rounding
        assert!(close(to_fixed(0.5, 2), 0.5));
    }

    #[test]
    fn predict_outcome_matches_elo_formula() {
        // P(A) for ratings (400, 480):
        //   1 / (1 + 10^((480-400)/400)) = 1 / (1 + 10^0.2) = 0.38686... -> 0.39
        // P(B) = 1 / (1 + 10^((400-480)/400)) = 1 / (1 + 10^-0.2) = 0.61314... -> 0.61
        let (pa, pb) = predict_outcome((400, 480));
        assert!(close(pa, 0.39), "P(A) was {}", pa);
        assert!(close(pb, 0.61), "P(B) was {}", pb);
        // Complementary outcomes must sum to 1.
        assert!(close(pa + pb, 1.0));
    }

    #[test]
    fn equal_ratings_are_fifty_fifty() {
        let (pa, pb) = predict_outcome((400, 400));
        assert!(close(pa, 0.5));
        assert!(close(pb, 0.5));
    }

    #[test]
    fn winner_rating_increases_loser_decreases() {
        // Bug #3: the trait picked as rarer (score 1.0) in an even matchup
        // (expected 0.5) must GAIN rating, so descending-elo sort puts the
        // rarest trait at rank 1.
        let winner = update_rating(&400, &1.0, &0.5);
        assert!(winner > 400, "winner should gain rating, got {}", winner);
        let loser = update_rating(&400, &0.0, &0.5);
        assert!(loser < 400, "loser should lose rating, got {}", loser);
    }
}
