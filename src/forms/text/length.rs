// The IME may replace marked text while the selection is a collapsed caret.
pub(crate) fn limit_utf16(
    text: &str,
    range: std::ops::Range<usize>,
    incoming: &str,
    maximum: usize,
) -> String {
    let retained =
        text[..range.start].encode_utf16().count() + text[range.end..].encode_utf16().count();
    let mut remaining = maximum.saturating_sub(retained);
    incoming
        .chars()
        .take_while(|ch| {
            if ch.len_utf16() > remaining {
                return false;
            }
            remaining -= ch.len_utf16();
            true
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn korean_marked_commit_at_limit() {
        assert_eq!(limit_utf16("가나다", 6..9, "다", 3), "다");
    }
    #[test]
    fn emoji_is_never_split() {
        assert_eq!(limit_utf16("가", 3..3, "😀", 2), "");
        assert_eq!(limit_utf16("가", 3..3, "😀a", 3), "😀");
    }
    #[test]
    fn replacement_counts_both_sides() {
        assert_eq!(limit_utf16("a😀b", 1..5, "나무", 3), "나");
        assert_eq!(limit_utf16("a😀b", 0..6, "한글", 2), "한글");
    }
}
