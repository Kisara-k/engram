// Home: what needs the owner and what the second brain took in. Its sections arrive with a later
// task; until then it shows its empty state.
import { api } from "../../core/api";
import { useStore } from "../../core/store";
import { Pending } from "../../design/ui";

const load = () => api.knowledgeHome();

export function HomeView() {
  const today = new Date().toLocaleDateString(undefined, { weekday: "long", day: "numeric", month: "long" });
  return (
    <div className="main single">
      <section className="panel glass" aria-label="Home">
        <header className="view-head">
          <p className="muted">{today}</p>
          <h2 className="home-title">Home</h2>
        </header>
        <Pending
          load={load}
          errorTitle="Home could not be loaded."
          action={{
            label: "Add a source",
            primary: true,
            onClick: () => void useStore.getState().go({ at: "add_source" }),
          }}
        >
          What your second brain takes in will show here.
        </Pending>
      </section>
    </div>
  );
}
