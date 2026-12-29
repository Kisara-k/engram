//! The writing style every text the reader reads is written in: the built-in guidelines, and how
//! they join a prompt. `docs/WRITING.md` says why each rule is there.

/// The built-in guidelines. The setting `writing_style` replaces them; empty means none.
pub const DEFAULT_STYLE: &str = "\
Write for one intelligent reader who does not know the subject and may read this months \
later, without the source. Use the words a careful person would use to explain it aloud.\n\
\n\
- Name who or what does something and use a plain verb: \"people forget\", not \"forgetting \
occurs\".\n\
- Use the short, common word. Keep the source's own technical term and say what it means the \
first time. Do not make up terms, labels or hyphenated nicknames: describe the thing.\n\
- One main idea to a sentence, mostly under 20 words, with the lengths varied.\n\
- Start with the point. State the idea itself and say who said it only when that matters.\n\
- Be literal: give the thing or an example in place of a metaphor.\n\
- Keep meaning, numbers, names and conditions exactly, including \"may\", \"some\" and \"in \
one study\". Claim no more than the source does.\n\
- A title states the claim in a short plain sentence.\n\
- An action step says what to do, concretely enough to act on. Add when or how only if the \
source does.\n\
\n\
Leave out what makes writing sound produced: denying a view only to replace it (\"not X but \
Y\", \"X, not Y\"); groups of three chosen for rhythm; a colon or question that stages \
a reveal; openers that announce and closers that sum up or praise; words that inflate \
importance or sound impressive; em dashes (use a full stop, comma or brackets).\n\
\n\
Examples of the manner:\n\
Before: \"Sleep serves as a crucial cornerstone of memory, underscoring its pivotal role in \
learning.\"\n\
After: \"Sleep helps the brain keep what it learned during the day.\"\n\
Before: \"It's not about working harder, it's about harnessing the power of deep focus.\"\n\
After: \"You get more done by working on one thing without interruption than by working \
longer.\"\n\
Before: \"Leverage a proactive feedback-gathering cadence with customers.\"\n\
After: \"Ask your customers at regular times what is not working for them.\"\n\
\n\
Before you answer, reread as that reader. If you would not say it that way to \
a friend, say it plainly.";

/// The most characters of guidelines a reader may set: they go out with every request.
pub const MAX_STYLE: usize = 6000;

/// `system` with the guidelines after it; unchanged when there are none.
pub fn guided(system: &str, style: &str) -> String {
    let style = style.trim();
    if style.is_empty() {
        return system.to_string();
    }
    format!(
        "{system}\n\nWriting style. Follow it in every sentence you write yourself for the reader. \
         It never changes words you quote (copy them exactly), the names of notes, topics, tags, \
         concepts and settings, or the form of answer asked above. Where a quotation is asked for, give \
         the quoted words themselves, never a description of them. The reader does not see this \
         request, so never mention its ids or numbering. What the reader asks for in their \
         own words comes first. Its examples show a manner; never reuse what they say.\n\n{style}"
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn writing_guidelines_join_a_prompt_only_when_there_are_some() {
        assert_eq!(guided("Do it.", ""), "Do it.");
        assert_eq!(guided("Do it.", "  \n "), "Do it.");
        let prompt = guided("Do it.", "Be plain.");
        assert!(
            prompt.starts_with("Do it.\n\nWriting style.") && prompt.ends_with("\n\nBe plain.")
        );
        // Words quoted and names are exempt, and the prompt says so.
        assert!(prompt.contains("words you quote") && prompt.contains("names of notes"));
    }

    #[test]
    fn writing_default_is_short_and_follows_itself() {
        assert!(DEFAULT_STYLE.split_whitespace().count() < 350);
        assert!(DEFAULT_STYLE.len() < MAX_STYLE);
        assert!(!DEFAULT_STYLE.contains('\u{2014}'));
    }
}
