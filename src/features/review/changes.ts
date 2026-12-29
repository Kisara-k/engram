// The owner's changes to a waiting review: made here at once, sent one after the other, and taken
// back by sending what was there before.
import { useCallback, useRef, useState } from "react";
import { api, type IdeaPatch, type Review, type ReviewPatch } from "../../core/api";
import { useStore } from "../../core/store";

export function patched(review: Review, patch: ReviewPatch): Review {
  const ideas = new Map(patch.ideas?.map((p) => [p.id, p]));
  const asked = new Map(patch.questions?.map((q) => [q.id, q]));
  return {
    ...review,
    // What a patch does not name stays the same object, so its row is not drawn again.
    ideas: ideas.size
      ? review.ideas.map((i) => (ideas.has(i.id) ? { ...i, ...ideas.get(i.id) } : i))
      : review.ideas,
    questions: asked.size ? review.questions.map((q) => ({ ...q, ...asked.get(q.id) })) : review.questions,
  };
}

/** The patch that puts back what `patch` changes. */
export function inverse(review: Review, patch: ReviewPatch): ReviewPatch {
  const back: ReviewPatch = {};
  if (patch.ideas)
    back.ideas = patch.ideas.flatMap((change) => {
      const idea = review.ideas.find((i) => i.id === change.id);
      if (!idea) return [];
      const before = Object.keys(change).map((key) => {
        const value = idea[key as keyof IdeaPatch];
        // Only a text can be missing, and an empty one takes it away.
        return [key, value ?? ""];
      });
      return [Object.fromEntries(before) as unknown as IdeaPatch];
    });
  if (patch.questions)
    back.questions = patch.questions.flatMap(({ id }) => {
      const question = review.questions.find((q) => q.id === id);
      return question ? [{ id, ticked: question.ticked }] : [];
    });
  return back;
}

export function useReviewChanges(id: number | null, reload: () => Promise<void>) {
  const [review, setReview] = useState<Review | null>(null);
  const now = useRef<Review | null>(null);
  const past = useRef<ReviewPatch[]>([]);
  const [undoable, setUndoable] = useState(false);
  // Changes go one after the other, and Save waits for the last.
  const queue = useRef<Promise<unknown>>(Promise.resolve());

  const show = useCallback((next: Review | null) => {
    now.current = next;
    setReview(next);
  }, []);

  /** A review as the core has it; what could be taken back before is gone. */
  const take = useCallback(
    (found: Review) => {
      past.current = [];
      setUndoable(false);
      show(found);
    },
    [show],
  );

  const send = useCallback(
    (patch: ReviewPatch) => {
      if (id === null || !now.current) return;
      show(patched(now.current, patch));
      const quoted = new Set(patch.ideas?.filter((p) => p.quote !== undefined).map((p) => p.id));
      queue.current = queue.current
        .then(() => api.reviewUpdate(id, patch))
        .then((saved) => {
          if (quoted.size === 0 || !now.current) return;
          // A new quote is looked up in the source by the core.
          const found = new Map(saved.ideas.map((i) => [i.id, i]));
          show({
            ...now.current,
            ideas: now.current.ideas.map((i) => {
              const looked = quoted.has(i.id) ? found.get(i.id) : undefined;
              return looked ? { ...i, passage: looked.passage, doubt: looked.doubt } : i;
            }),
          });
        })
        .catch(async (e) => {
          useStore.getState().fail(e);
          await reload();
        });
    },
    [id, reload, show],
  );

  const change = useCallback(
    (patch: ReviewPatch) => {
      if (!now.current) return;
      past.current.push(inverse(now.current, patch));
      setUndoable(true);
      send(patch);
    },
    [send],
  );

  /** Takes the last change back. Gives the one idea it was about. */
  const undo = useCallback((): number | null => {
    const back = past.current.pop();
    setUndoable(past.current.length > 0);
    if (!back) return null;
    send(back);
    return back.ideas?.length === 1 ? back.ideas[0].id : null;
  }, [send]);

  const settled = useCallback(() => queue.current, []);
  return { review, now, take, change, undo, undoable, settled };
}
