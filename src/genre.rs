//! Canonical genre names.
//!
//! Tags in the wild spell the same genre in several ways ("Dubstep",
//! "Dub Step", "dub-step", `dubstep`). `getGenres` merges them into one
//! canonical name, so filters must match every stored spelling too —
//! otherwise a genre is listed but `byGenre` returns nothing.

/// Groups of spellings that mean the same genre. The first entry is the
/// canonical (displayed) form; all entries are lowercase and trimmed.
const GROUPS: &[&[&str]] = &[
    &["dubstep", "dub step", "dub-step"],
    &["drum and bass", "drum n bass", "drum & bass", "dnb", "d&b"],
    &["hip hop", "hip-hop", "hiphop"],
    &["r&b", "rnb", "r and b", "rhythm and blues"],
    &["electronic", "electronica"],
];

fn clean(name: &str) -> String {
    name.trim()
        .to_lowercase()
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
}

/// Canonical, lowercase name used for display and grouping.
pub fn normalize(name: &str) -> String {
    let value = clean(name);
    for group in GROUPS {
        if group.contains(&value.as_str()) {
            return group[0].to_string();
        }
    }
    value
}

/// Every stored spelling that normalizes to the same genre as `input`,
/// lowercase and trimmed. Used to build `IN (...)` filters that also match
/// legacy rows written before canonicalization.
pub fn variants(input: &str) -> Vec<String> {
    let canonical = normalize(input);
    for group in GROUPS {
        if group.contains(&canonical.as_str()) {
            return group.iter().map(|value| value.to_string()).collect();
        }
    }
    vec![canonical]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn aliases_share_a_canonical_name() {
        assert_eq!(normalize("Dub Step"), "dubstep");
        assert_eq!(normalize("dub-step"), "dubstep");
        assert_eq!(normalize("  DUBSTEP "), "dubstep");
        assert_eq!(normalize("Drum & Bass"), "drum and bass");
        assert_eq!(normalize("DNB"), "drum and bass");
        assert_eq!(normalize("Hip-Hop"), "hip hop");
    }

    #[test]
    fn variants_cover_every_stored_spelling() {
        let dubstep = variants("Dubstep");
        assert!(dubstep.contains(&"dubstep".to_string()));
        assert!(dubstep.contains(&"dub step".to_string()));
        assert!(dubstep.contains(&"dub-step".to_string()));

        // Asking with an alias gives the same set as asking with the canonical.
        assert_eq!(variants("DUB STEP"), dubstep);
    }

    #[test]
    fn unknown_genre_matches_its_normalized_form_only() {
        assert_eq!(variants("Trip-Hop"), vec!["trip-hop".to_string()]);
        assert_eq!(normalize("  Psy Trance "), "psy trance");
    }
}
