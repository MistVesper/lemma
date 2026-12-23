const KEPT_BYTES: usize = 32 * 1024;
const OMISSION_START: &str = "\n[";
const OMISSION_END: &str = " bytes omitted]\n";

/// Output of a running tool, reduced to its first and last 32 KiB.
///
/// A replayed run already carries an omission line of the engine; its count joins the count of
/// the bytes omitted here.
#[derive(Debug, Default)]
pub(crate) struct StreamedOutput {
    head: String,
    tail: String,
    omitted: usize,
}

impl StreamedOutput {
    pub(crate) fn push(&mut self, delta: &str) {
        let Some((before, omitted, after)) = split_omission(delta) else {
            self.append(delta);
            return;
        };
        self.append(before);
        self.omitted += self.tail.len() + omitted;
        self.tail.clear();
        self.append(after);
    }

    pub(crate) fn text(&self) -> String {
        let Self {
            head,
            tail,
            omitted,
        } = self;
        if *omitted == 0 {
            return format!("{head}{tail}");
        }
        format!("{head}{OMISSION_START}{omitted}{OMISSION_END}{tail}")
    }

    fn append(&mut self, text: &str) {
        let head_grows = self.tail.is_empty() && self.omitted == 0;
        let head_room = if head_grows {
            KEPT_BYTES - self.head.len()
        } else {
            0
        };
        let (head, tail) = text.split_at(text.floor_char_boundary(head_room));
        self.head.push_str(head);
        self.tail.push_str(tail);
        let excess = self.tail.len().saturating_sub(KEPT_BYTES);
        let cut = self.tail.ceil_char_boundary(excess);
        self.tail.drain(..cut);
        self.omitted += cut;
    }
}

fn split_omission(delta: &str) -> Option<(&str, usize, &str)> {
    let (before, after) = delta.split_once(OMISSION_END)?;
    let (before, omitted) = before.rsplit_once(OMISSION_START)?;
    Some((before, omitted.parse().ok()?, after))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn streamed(deltas: &[&str]) -> String {
        let mut output = StreamedOutput::default();
        for delta in deltas {
            output.push(delta);
        }
        output.text()
    }

    #[test]
    fn output_within_both_ends_stays_whole() {
        let ascii = "a".repeat(KEPT_BYTES - 1);
        let rest = "b".repeat(KEPT_BYTES - 5);

        let text = streamed(&[&ascii, "中", "x", &rest]);

        assert_eq!(text, format!("{ascii}中x{rest}"));
    }

    #[test]
    fn the_middle_is_counted_and_cut_at_character_boundaries() {
        let head = "a".repeat(KEPT_BYTES - 2);
        let tail = "b".repeat(KEPT_BYTES - 2);

        let text = streamed(&[&head, "中文", &"x".repeat(100), "🦀", &tail]);

        let omitted = "中文".len() + 100 + "🦀".len();
        assert_eq!(text, format!("{head}\n[{omitted} bytes omitted]\n{tail}"));
    }

    #[test]
    fn one_large_delta_keeps_the_same_ends_as_many_small_ones() {
        let whole = "0123456789中".repeat(10_000);
        let pieces: Vec<String> = whole.chars().map(String::from).collect();
        let pieces: Vec<&str> = pieces.iter().map(String::as_str).collect();

        assert_eq!(streamed(&[&whole]), streamed(&pieces));
    }

    #[test]
    fn the_omission_line_of_the_engine_adds_to_the_count() {
        let head = "a".repeat(KEPT_BYTES);
        let tail = "b".repeat(KEPT_BYTES);
        let replayed = format!("{head}\n[65536 bytes omitted]\n{tail}");

        assert_eq!(streamed(&[&replayed]), replayed);
        assert_eq!(
            streamed(&[&replayed, "cc"]),
            format!(
                "{head}\n[65538 bytes omitted]\n{}cc",
                "b".repeat(KEPT_BYTES - 2)
            )
        );
        assert_eq!(
            streamed(&["short", "\n[9 bytes omitted]\n", "end"]),
            "short\n[9 bytes omitted]\nend"
        );
    }

    #[test]
    fn text_that_only_resembles_an_omission_line_is_output() {
        assert_eq!(
            streamed(&["\n[some bytes omitted]\n"]),
            "\n[some bytes omitted]\n"
        );
    }
}
