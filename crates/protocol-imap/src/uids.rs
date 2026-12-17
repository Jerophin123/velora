use async_imap::imap_proto::rfc4315::UidSetMember;

/// Writes identifiers as a compact IMAP set such as `1:4,9`.
pub fn set(uids: &[String]) -> String {
    let mut numbers: Vec<u32> = uids.iter().filter_map(|uid| uid.parse().ok()).collect();
    numbers.sort_unstable();
    numbers.dedup();
    let mut parts: Vec<String> = Vec::new();
    let mut index = 0;
    while index < numbers.len() {
        let first = numbers[index];
        let mut last = first;
        while numbers.get(index + 1) == Some(&(last + 1)) {
            index += 1;
            last += 1;
        }
        parts.push(if first == last { first.to_string() } else { format!("{first}:{last}") });
        index += 1;
    }
    parts.join(",")
}

/// Lists a set sent by the server, in the server's order. Absurdly large ones are cut off.
pub fn expand(members: &[UidSetMember]) -> Vec<u32> {
    let each = members.iter().flat_map(|member| match member {
        UidSetMember::Uid(uid) => *uid..=*uid,
        UidSetMember::UidRange(range) => {
            let (a, b) = (*range.start(), *range.end());
            a.min(b)..=a.max(b)
        }
    });
    each.take(100_000).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sets_are_compact() {
        let uids = ["9", "2", "1", "3", "3", "x"].map(String::from);
        assert_eq!(set(&uids), "1:3,9");
        assert_eq!(expand(&[(2..=4).into(), 9.into()]), [2, 3, 4, 9]);
    }
}
