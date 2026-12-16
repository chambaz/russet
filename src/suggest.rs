//! Conservative typo suggestions. Never pick a winner from a partial search.
const MAX_LENGTH: usize = 128;

pub(crate) fn closest<'a, T>(
    input: &str,
    choices: impl IntoIterator<Item = (&'a str, T)>,
    budget: &mut usize,
) -> Option<T> {
    let length = input.chars().take(MAX_LENGTH + 1).count();
    let limit = match length {
        3..=5 => 1,
        6..=11 => 2,
        12..=MAX_LENGTH => 3,
        _ => return None,
    };
    if *budget == 0 {
        return None;
    }
    let letters: Vec<_> = input.chars().collect();
    let mut best = limit + 1;
    let mut result = None;
    for (name, value) in choices {
        *budget = budget.checked_sub(1)?;
        let size = name.chars().take(MAX_LENGTH + 1).count();
        if size > MAX_LENGTH || size.abs_diff(length) > limit {
            continue;
        }
        let score = if name.eq_ignore_ascii_case(input) {
            0
        } else {
            distance(&letters, name, limit)
        };
        if score < best {
            result = Some(value);
            best = score;
        } else if score == best {
            result = None;
        }
    }
    result
}

// Levenshtein distance needs just the previous row. Stop as soon as no
// prefix could still produce a match within the edit limit.
fn distance(input: &[char], name: &str, limit: usize) -> usize {
    let mut row = [0; MAX_LENGTH + 1];
    let row = &mut row[..=input.len()];
    for (i, cell) in row.iter_mut().enumerate() {
        *cell = i;
    }
    for letter in name.chars() {
        let mut diagonal = row[0];
        row[0] += 1;
        let mut minimum = row[0];
        for (i, &original) in input.iter().enumerate() {
            let next = (diagonal + usize::from(original != letter)).min(1 + row[i].min(row[i + 1]));
            diagonal = std::mem::replace(&mut row[i + 1], next);
            minimum = minimum.min(next);
        }
        if minimum > limit {
            return limit + 1;
        }
    }
    row[input.len()]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_a_unique_match_after_a_complete_search_is_useful() {
        let choose = |input, names: &[&'static str], mut budget| {
            closest(input, names.iter().map(|&n| (n, n)), &mut budget)
        };
        assert_eq!(choose("cafe", &["café"], 1), Some("café"));
        assert_eq!(choose("Moon", &["moons", "moon"], 2), Some("moon"));
        assert_eq!(choose("cart", &["cast", "card"], 2), None);
        assert_eq!(choose("cart", &["card", "cast"], 1), None);
        assert_eq!(choose("ab", &["abc"], 1), None);
        assert_eq!(choose("release", &["preview"], 1), None);
        assert_eq!(choose(&"x".repeat(129), &["x"], 1), None);
    }
}
