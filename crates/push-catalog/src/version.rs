//! Which of two versions is newer. Rules: semver.org, 11. A `v` before it does not count.

use std::cmp::Ordering;

#[derive(PartialEq, Eq, Debug)]
struct Version<'a> {
    numbers: [u64; 3],
    /// After the first `-`. A version without it is newer than each one with it.
    before: Option<&'a str>,
}

fn read(s: &str) -> Option<Version<'_>> {
    let s = s.trim();
    let s = s.strip_prefix('v').unwrap_or(s);
    let s = s.split('+').next()?;
    let (numbers, before) = match s.split_once('-') {
        Some((_, "")) => return None,
        Some((numbers, before)) => (numbers, Some(before)),
        None => (s, None),
    };
    let mut parts = numbers.split('.').map(|p| {
        let digits = !p.is_empty() && p.bytes().all(|c| c.is_ascii_digit());
        digits.then(|| p.parse().ok()).flatten()
    });
    let numbers = [parts.next()??, parts.next()??, parts.next()??];
    parts
        .next()
        .is_none()
        .then_some(Version { numbers, before })
}

fn compare(a: &Version, b: &Version) -> Ordering {
    let before = match (a.before, b.before) {
        (None, None) => Ordering::Equal,
        (None, _) => Ordering::Greater,
        (_, None) => Ordering::Less,
        (Some(a), Some(b)) => names(a, b),
    };
    a.numbers.cmp(&b.numbers).then(before)
}

fn names(a: &str, b: &str) -> Ordering {
    let one = |(a, b): (&str, &str)| match (a.parse::<u64>(), b.parse::<u64>()) {
        (Ok(a), Ok(b)) => a.cmp(&b),
        (Ok(_), _) => Ordering::Less,
        (_, Ok(_)) => Ordering::Greater,
        _ => a.cmp(b),
    };
    let differs = a.split('.').zip(b.split('.')).map(one).find(|o| o.is_ne());
    differs.unwrap_or_else(|| a.split('.').count().cmp(&b.split('.').count()))
}

/// Is `a` newer than `b`? None: one of them is no version, so nobody knows.
pub fn newer(a: &str, b: &str) -> Option<bool> {
    Some(compare(&read(a)?, &read(b)?).is_gt())
}

/// Also for names that are no versions: `v1.0` and `1.0`.
pub fn same(a: &str, b: &str) -> bool {
    fn bare(s: &str) -> &str {
        let s = s.trim();
        s.strip_prefix('v').unwrap_or(s)
    }
    match (read(a), read(b)) {
        (Some(a), Some(b)) => compare(&a, &b).is_eq(),
        _ => bare(a) == bare(b),
    }
}

/// Not alpha, beta or rc.
pub(crate) fn is_final(s: &str) -> bool {
    read(s).is_some_and(|v| v.before.is_none())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The list of the Go app, and a few more.
    #[test]
    fn versions() {
        let order = [
            "v0.1.0-1",
            "v0.1.0-alpha",
            "v0.1.0-alpha.1",
            "v0.1.0-beta",
            "v0.1.0-rc.1",
            "v0.1.0-rc.2",
            "v0.1.0-rc.10",
            "v0.1.0",
            "v0.1.1-alpha",
            "v0.1.1",
            "v0.2.0-alpha",
            "v1.0.0",
            "v1.10.0",
        ];
        for (i, a) in order.iter().enumerate() {
            for (j, b) in order.iter().enumerate() {
                assert_eq!(newer(a, b), Some(i > j), "{a} {b}");
            }
        }
        assert_eq!(newer("v1.0.0", "1.0.0"), Some(false));
        for (a, b) in [("v1.0.0", "1.0.0"), ("v1.0", "1.0"), ("dev", "dev")] {
            assert!(same(a, b), "{a} {b}");
        }
        for (a, b) in [("1.0.1", "1.0.0"), ("1.0", "1.0.0"), ("1.0", "1.1")] {
            assert!(!same(a, b), "{a} {b}");
        }
        assert_eq!(newer("1.0.1+build", "1.0.0"), Some(true));
        for bad in [
            "", "dev", "1.0", "1.0.0.0", "1.0.0-", "1.+1.0", "1..0", "-1.0.0",
        ] {
            assert_eq!(newer(bad, "1.0.0"), None, "{bad}");
            assert_eq!(newer("1.0.0", bad), None, "{bad}");
        }
    }
}
