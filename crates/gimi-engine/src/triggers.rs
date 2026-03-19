use gimi_core::{GitEvent, PathFilter, Trigger};

/// Check if a git event matches a trigger definition.
///
/// Evaluates event type, branch pattern, and path filters.
pub fn matches_git_trigger(
    trigger: &Trigger,
    event: &GitEvent,
    branch: &str,
    changed_paths: &[String],
) -> bool {
    match trigger {
        Trigger::Git {
            events,
            branches,
            paths,
        } => {
            // Event must match
            if !events.contains(event) {
                return false;
            }

            // Branch must match at least one pattern
            let branch_matches = branches.iter().any(|pattern| {
                if pattern.contains('*') {
                    glob_match(pattern, branch)
                } else {
                    pattern == branch
                }
            });

            if !branch_matches {
                return false;
            }

            // Path filter (if specified)
            if let Some(path_filter) = paths {
                return matches_path_filter(path_filter, changed_paths);
            }

            true
        }
        _ => false,
    }
}

/// Check if changed paths match include/exclude filters.
fn matches_path_filter(filter: &PathFilter, changed_paths: &[String]) -> bool {
    // If include is specified, at least one changed path must match
    let included = if filter.include.is_empty() {
        true
    } else {
        changed_paths
            .iter()
            .any(|path| filter.include.iter().any(|pattern| glob_match(pattern, path)))
    };

    if !included {
        return false;
    }

    // If exclude is specified, no changed path should be exclusively excluded
    if !filter.exclude.is_empty() {
        let all_excluded = changed_paths
            .iter()
            .all(|path| filter.exclude.iter().any(|pattern| glob_match(pattern, path)));
        if all_excluded {
            return false;
        }
    }

    true
}

/// Simple glob matching supporting `*` (single segment) and `**` (any segments).
fn glob_match(pattern: &str, text: &str) -> bool {
    let pattern_parts: Vec<&str> = pattern.split('/').collect();
    let text_parts: Vec<&str> = text.split('/').collect();
    glob_match_parts(&pattern_parts, &text_parts)
}

fn glob_match_parts(pattern: &[&str], text: &[&str]) -> bool {
    if pattern.is_empty() {
        return text.is_empty();
    }

    if pattern[0] == "**" {
        // ** matches zero or more path segments
        for i in 0..=text.len() {
            if glob_match_parts(&pattern[1..], &text[i..]) {
                return true;
            }
        }
        return false;
    }

    if text.is_empty() {
        return false;
    }

    if segment_matches(pattern[0], text[0]) {
        glob_match_parts(&pattern[1..], &text[1..])
    } else {
        false
    }
}

/// Match a single path segment against a pattern with `*` wildcard.
fn segment_matches(pattern: &str, text: &str) -> bool {
    if pattern == "*" {
        return true;
    }

    if let Some(prefix) = pattern.strip_suffix('*') {
        return text.starts_with(prefix);
    }

    if let Some(suffix) = pattern.strip_prefix('*') {
        return text.ends_with(suffix);
    }

    pattern == text
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn glob_match_exact() {
        assert!(glob_match("src/main.rs", "src/main.rs"));
        assert!(!glob_match("src/main.rs", "src/lib.rs"));
    }

    #[test]
    fn glob_match_star() {
        assert!(glob_match("src/*", "src/main.rs"));
        assert!(!glob_match("src/*", "src/foo/bar.rs"));
    }

    #[test]
    fn glob_match_double_star() {
        assert!(glob_match("src/**", "src/main.rs"));
        assert!(glob_match("src/**", "src/foo/bar.rs"));
        assert!(!glob_match("src/**", "docs/readme.md"));
    }

    #[test]
    fn git_trigger_matches() {
        let trigger = Trigger::Git {
            events: vec![GitEvent::Push],
            branches: vec!["main".to_string(), "release/*".to_string()],
            paths: Some(PathFilter {
                include: vec!["src/**".to_string()],
                exclude: vec!["docs/**".to_string()],
            }),
        };

        assert!(matches_git_trigger(
            &trigger,
            &GitEvent::Push,
            "main",
            &["src/main.rs".to_string()]
        ));

        assert!(!matches_git_trigger(
            &trigger,
            &GitEvent::PullRequest,
            "main",
            &["src/main.rs".to_string()]
        ));

        assert!(!matches_git_trigger(
            &trigger,
            &GitEvent::Push,
            "develop",
            &["src/main.rs".to_string()]
        ));
    }
}
