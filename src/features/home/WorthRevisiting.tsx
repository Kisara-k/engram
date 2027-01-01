// Ideas worth coming back to, each with its reason. What the owner says of one changes what comes next.
import { api, type Revisit } from "../../core/api";
import { useStore } from "../../core/store";
import { KindDot, RevealGroup } from "../../design/ui";
import { focusSection, HomeSection } from "./HomeSection";
import { toast } from "../../theme-kit/ui/toast";
import { undoWith } from "../history/undo";

export function WorthRevisiting(props: { ideas: Revisit[]; onChanged: () => void; first?: boolean }) {
  const { ideas, onChanged, first } = props;
  const answer = async (idea: Revisit, less: boolean) => {
    try {
      await api.revisitAnswer(idea.path, less ? idea.why : null);
      onChanged();
      const said = less
        ? `Ideas like "${idea.name}" will be shown less often.`
        : `"${idea.name}" marked as seen`;
      toast(said, "success", {
        undo: undoWith(async () => {
          await api.revisitUnanswer(idea.path);
          onChanged();
        }),
      });
    } catch (e) {
      useStore.getState().fail(e);
    }
  };
  return (
    <HomeSection title="Worth revisiting" first={first}>
      {ideas.map((idea) => (
        <li key={idea.path}>
          <RevealGroup
            className="home-row"
            controls={[true, false].map((less) => (
              <button
                key={String(less)}
                type="button"
                className="btn ghost small"
                aria-label={`${less ? "Less like this" : "Seen"}: ${idea.name}`}
                onClick={(e) => {
                  focusSection(e.currentTarget);
                  void answer(idea, less);
                }}
              >
                {less ? "Less like this" : "Seen"}
              </button>
            ))}
          >
            <button
              type="button"
              className="home-link home-offer with-mark"
              onClick={() => void useStore.getState().open(idea.path)}
            >
              <KindDot kind={idea.kind} />
              <span className="home-main">
                <span>{idea.name}</span>
                <span className="secondary">{idea.reason}</span>
              </span>
            </button>
          </RevealGroup>
        </li>
      ))}
    </HomeSection>
  );
}
