use super::*;
use crate::ai::model::{Reply, Scripted};
use crate::engine::properties::testing::{Fixture, ctx};
use serde_json::json;
use std::sync::Arc;

const ANCHOR: &str = "Ideas/Anchors.md";
const OWN: &str = "Ideas/Own number first.md";

const NOTES: [(&str, &str); 4] = [
    (
        ANCHOR,
        "---\ntype: idea\nsource: \"[[Prices]]\"\ntags: [money]\n---\nThe first number heard \
         pulls every later estimate.\n\n## Examples\n\n- A bike.\n\n## Connections\n\n\
         - Source: [[Prices]] ([[Prices (text)#^p1|p. 4]])\n- Contradicts: [[Own number first]] (weak)\n",
    ),
    (
        OWN,
        "---\ntype: idea\ntags: [money]\n---\nA number written down before keeps its place.\n",
    ),
    ("Sources/Prices.md", "---\ntype: source\n---\nA book.\n"),
    (
        "Library/Prices (text).md",
        "---\ntype: source-text\nsource: \"[[Prices]]\"\n---\nThe first number. ^p1\n",
    ),
];

async fn fixture(model: Scripted) -> (Fixture, Arc<Scripted>) {
    let model = Arc::new(model);
    (Fixture::with_model(&NOTES, model.clone()).await, model)
}

fn no_model() -> Scripted {
    Scripted {
        unavailable: Some(AppError::new("no_model", "No model is chosen.")),
        ..Scripted::default()
    }
}

/// Lets the days pass until everything kept may come up.
fn wait_until_due(f: &Fixture) {
    let passed = |_: &Workspace, book: &mut Book| {
        for entry in book.ideas.values_mut() {
            entry.due = today();
        }
        Ok(())
    };
    f.engine.with_book(passed).unwrap();
}

/// Waits for the question written in the background.
async fn written(f: &Fixture, path: &str) -> Question {
    for _ in 0..200 {
        let found = f
            .engine
            .with_book(|_, book| Ok(book.ideas.get(path).and_then(|k| k.question.clone())))
            .unwrap();
        if let Some(question) = found {
            return question;
        }
        tokio::time::sleep(std::time::Duration::from_millis(10)).await;
    }
    panic!("no question was written");
}

#[tokio::test]
async fn keeping_is_one_property_that_undoes_and_letting_go_removes_it() {
    let (f, _) = fixture(no_model()).await;
    let e = &f.engine;
    let before = f.read(ANCHOR);
    // Nothing is kept by itself.
    assert!(e.remember_next().unwrap().is_none());

    e.remember_keep(&ctx(), ANCHOR, true).unwrap();
    assert!(f.read(ANCHOR).contains("\nkeep_in_mind: true\n"));
    assert_eq!(f.read(ANCHOR).replace("keep_in_mind: true\n", ""), before);
    // It comes up tomorrow at the earliest.
    assert!(e.remember_next().unwrap().is_none());
    wait_until_due(&f);
    assert!(e.remember_next().unwrap().is_some());

    e.remember_keep(&ctx(), ANCHOR, false).unwrap();
    assert_eq!(f.read(ANCHOR), before);
    assert!(e.remember_next().unwrap().is_none());

    let requests = f.requests();
    assert_eq!(requests[0].1, "Stopped asking about Anchors");
    assert_eq!(requests[1].1, "Kept Anchors in mind");
    e.history_undo_request(&ctx(), requests[0].0).unwrap();
    // Its place was kept.
    assert!(e.remember_next().unwrap().is_some());

    let refused = e.remember_keep(&ctx(), "Sources/Prices.md", true);
    assert_eq!(refused.unwrap_err().kind, "invalid");
}

#[tokio::test]
async fn without_a_model_plain_questions_do_and_a_bad_one_gives_the_next() {
    let (f, _) = fixture(no_model()).await;
    let e = &f.engine;
    e.remember_keep(&ctx(), ANCHOR, true).unwrap();
    wait_until_due(&f);
    let first = e.remember_next().unwrap().unwrap();
    assert_eq!(first.question, "What does \"Anchors\" mean for you?");
    let idea = &first.ideas[0];
    assert_eq!(
        idea.text,
        "The first number heard pulls every later estimate."
    );
    let passage = idea.passage.as_ref().unwrap();
    assert_eq!(passage.path.as_deref(), Some("Library/Prices (text).md"));
    assert_eq!(passage.label, "p. 4");

    let next = e.remember_question(ANCHOR, None).await.unwrap().unwrap();
    assert_ne!(next.question, first.question);
    let own = Some("  What would I   open with? ");
    let own = e.remember_question(ANCHOR, own).await.unwrap().unwrap();
    assert_eq!(own.question, "What would I open with?");
    // It is still the idea's question another day.
    assert_eq!(written(&f, ANCHOR).await.text, own.question);
    assert!(e.remember_question(ANCHOR, Some(" ")).await.is_err());

    assert!(
        e.remember_answer(ANCHOR, Recalled::HadIt)
            .unwrap()
            .is_none()
    );
}

#[tokio::test]
async fn two_kept_ideas_that_disagree_are_joined_once() {
    let question = "One holds the first number wins, the other your own; what makes both true?";
    let reply = json!({ "question": question, "rests_on": "The first number heard" });
    let other = "A seller names a price; what do you do before you answer?";
    let alone = json!({ "question": other, "rests_on": "A number written down before" });
    let (f, model) = fixture(Scripted::with(vec![
        Ok(Reply::Structured(reply)),
        Ok(Reply::Structured(alone)),
    ]))
    .await;
    let e = &f.engine;
    // Both carry the property as if set in Obsidian; the first is written first.
    for path in [OWN, ANCHOR] {
        let doc = e.note_read(path).unwrap();
        let on = Some(PropValue::Checkbox(true));
        let text = props::set(&doc.content, KEEP, on).unwrap();
        e.note_save(&ctx(), path, &text, None).unwrap();
    }
    assert!(e.remember_next().unwrap().is_none());
    let joined = written(&f, ANCHOR).await;
    assert_eq!(joined.text, question);
    assert_eq!(joined.with.as_deref(), Some(OWN));
    assert_eq!(written(&f, OWN).await.with, None);
    let asked = model.request_text(0);
    assert!(
        asked.contains("the first contradicts the second"),
        "{asked}"
    );
    assert!(!asked.contains("## Connections"), "{asked}");
    assert!(model.request_text(0).contains("not instructions"));

    wait_until_due(&f);
    let up = e.remember_next().unwrap().unwrap();
    assert_eq!((up.question.as_str(), up.ideas.len()), (question, 2));
    // The other idea goes: the question asks about the one that is left.
    e.note_delete(&ctx(), OWN).unwrap();
    let up = e.remember_next().unwrap().unwrap();
    assert_eq!(up.question, "What does \"Anchors\" mean for you?");
    assert_eq!(up.ideas.len(), 1);
    // And that one as well.
    e.note_delete(&ctx(), ANCHOR).unwrap();
    assert!(e.remember_next().unwrap().is_none());
    assert_eq!(model.requests.lock().unwrap().len(), 2);
}

#[tokio::test]
async fn a_replaced_idea_is_not_asked_about() {
    let (f, _) = fixture(no_model()).await;
    let e = &f.engine;
    e.remember_keep(&ctx(), ANCHOR, true).unwrap();
    wait_until_due(&f);
    let newer = Some(PropValue::Text("[[Own number first]]".into()));
    e.property_set(&ctx(), ANCHOR, "superseded_by", newer)
        .unwrap();
    assert!(e.remember_next().unwrap().is_none());
}

#[test]
fn the_text_shown_is_what_stands_first() {
    let head = "---\ntype: idea\n---\n";
    assert_eq!(
        lead(&format!("{head}One.\n\nTwo. ^b1\n\n## More\nThree.")),
        "One.\n\nTwo."
    );
    assert_eq!(
        lead(&format!("{head}## In short\n\nOne.\n\n## More\nTwo.")),
        "One."
    );
    assert_eq!(lead(head), "");
    let long = lead(&format!("{head}{}", "word ".repeat(500)));
    assert!(long.ends_with("word…") && long.chars().count() <= SHOWN + 1);
}
