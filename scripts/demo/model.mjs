// Stands in for Ollama while the demo is made: answers Engram's requests from the replies written
// here, so that no model runs and no key is needed. What it returns is sample data.
import { createServer } from "node:http";

const sleep = (ms) => new Promise((done) => setTimeout(done, ms));
const learning = "learning/memory";

const step = (text, paragraph = null, quote = null) => ({ text, stated: quote !== null, quote, paragraph });
const found = (title, explanation, more = {}) => ({
  title, explanation, examples: [], actions: [], evidence: [], quote: null, paragraph: null,
  topic: learning, topic_reason: null, tags: [], concepts: [], ...more,
});
const placed = (importance, rank, reason, more = {}) => ({ importance, rank, reason, place: "new", note: null, links: [], ...more });
const tie = (note, relation, strength) => ({ note, relation, strength });

/** The article pasted in the demo of adding a source. */
export const ARTICLE = {
  title: "The Two-Minute Review",
  text: [
    "Most of what we read is gone by the next evening. The usual answer is to read it again at the weekend. A shorter answer works better: two minutes, the same evening, with the book closed.",
    "In a small class of 24 students, those who took two minutes in the evening needed 25 minutes less to prepare for the test at the end of the month.",
    "Write down one question instead of underlining a page. A question asks something of you tomorrow. A yellow line does not.",
    "Then explain the answer to someone at breakfast. The place where you start to stumble is the place you have not understood yet.",
    "None of this replaces sleep. A night after the review does half of the work.",
  ].join("\n\n"),
};

/** What is "found" in each source, by its title. */
const SOURCES = {
  [ARTICLE.title]: {
    summary:
      "Two minutes of recall on the same evening save much longer reviews later. One written question does more than underlining, and explaining the answer to someone shows what is still unclear.",
    concepts: [{ name: "Retrieval practice", definition: "Bringing something to mind without looking it up." }],
    ideas: [
      [
        found("Two minutes the same evening save an hour later", "A very short recall on the day itself, with the book closed, keeps most of what a long review at the weekend would have to bring back.", {
          examples: ["Closing the book at night and saying what the chapter was about."],
          actions: [step("Take two minutes each evening with the book closed", 1, "A shorter answer works better: two minutes, the same evening, with the book closed.")],
          evidence: [{ kind: "figure", text: "25 minutes less preparation for the test, in a class of 24", quote: "needed 25 minutes less to prepare for the test at the end of the month", paragraph: 2 }],
          quote: "A shorter answer works better: two minutes, the same evening, with the book closed.", paragraph: 1,
          concepts: ["Retrieval practice"],
        }),
        placed("high", 1, "Gaps should grow says that waits get longer, but your notes had no first one.", {
          links: [tie("Gaps should grow", "supports", "strong"), tie("Cramming buys a day", "contradicts", "medium")],
        }),
      ],
      [
        found("One written question beats underlining a page", "A question has to be answered the next day, so it makes you recall. Underlining asks for nothing.", {
          actions: [step("Write one question per page instead of underlining", 3, "Write down one question instead of underlining a page.")],
          quote: "Write down one question instead of underlining a page.", paragraph: 3,
          concepts: ["Retrieval practice"],
        }),
        placed("high", 2, "Testing is a way of learning makes this claim already. The question instead of the underline is a new step for it.", {
          place: "add_to", note: "Testing is a way of learning",
        }),
      ],
      [
        found("Explaining to someone shows what is not understood", "The point where an explanation starts to stumble is the point that still needs work.", {
          quote: "The place where you start to stumble is the place you have not understood yet.", paragraph: 4,
          topic: "learning/practice",
        }),
        placed("low", 3, "Close to Rereading feels like knowing, with a way to notice it.", {
          links: [tie("Rereading feels like knowing", "supports", "medium")],
        }),
      ],
      [
        found("Sleep does half of the work", "A night after the review settles what was recalled.", {
          quote: "A night after the review does half of the work.", paragraph: 5,
        }),
        placed("low", 4, "Your note says this already.", { place: "covered", note: "Sleep finishes the day's learning" }),
      ],
    ],
  },
  "A Short Talk on Habits": {
    summary: "New habits hold when they are tied to something that already happens and start very small.",
    concepts: [{ name: "Habit", definition: "Something done without deciding to do it." }],
    ideas: [
      [
        found("Tie a new habit to an old one", "What already happens every day is the best reminder for what should happen next.", {
          examples: ["Reading one page while the coffee is brewing."],
          actions: [step("Put the book next to the coffee machine", 1, "Put the book where the coffee is.")],
          quote: "Put the book where the coffee is.", paragraph: 1, topic: "focus/routine", concepts: ["Habit"],
        }),
        placed("high", 1, "Adds a trigger to A fixed start beats a perfect plan.", { links: [tie("A fixed start beats a perfect plan", "supports", "strong")] }),
      ],
      [
        found("Make the first step too small to refuse", "One page or one minute is enough to begin, and beginning is the hard part.", {
          quote: "One page is enough.", paragraph: 2, topic: "focus/routine", concepts: ["Habit"],
        }),
        placed("high", 2, "Your notes have no advice on size.", { links: [tie("A fixed start beats a perfect plan", "supports", "medium")] }),
      ],
    ],
  },
  "Why We Skip Breaks": {
    summary: "Breaks are skipped when they feel earned instead of planned.",
    concepts: [{ name: "Attention", definition: "What you can keep on one thing before it wanders." }],
    ideas: [
      [
        found("A planned break is taken, an earned one is skipped", "A break that has to be deserved is put off until it no longer helps.", {
          actions: [step("Put two breaks into the calendar before the day starts")],
          quote: "Nobody ever feels they have earned it.", paragraph: 1, topic: "focus/routine", concepts: ["Attention"],
        }),
        placed("high", 1, "Follows from Attention is spent before it is noticed.", { links: [tie("Attention is spent before it is noticed", "supports", "strong")] }),
      ],
      [
        found("Five minutes away from the desk count, five at the screen do not", "Changing the window on the screen keeps the same attention busy.", {
          quote: "Five minutes with another screen is not a break.", paragraph: 2, topic: "focus/attention", concepts: ["Attention"],
        }),
        placed("low", 2, "Related to Interruptions cost more than their length.", {}),
      ],
    ],
  },
};
/** The sources that are there before anything is shown. */
export const HABITS = {
  title: "A Short Talk on Habits",
  text: "Put the book where the coffee is. What happens anyway will remind you.\n\nStart smaller than you think. One page is enough.",
};
export const BREAKS = {
  title: "Why We Skip Breaks",
  text: "We wait until a break is deserved. Nobody ever feels they have earned it.\n\nFive minutes with another screen is not a break. Stand up and leave the desk.",
};

export const REMEMBER = "What should I do to remember more of what I read?";
export const MORNING = "How do I keep my mornings free for real work?";
const ANSWERS = {
  [REMEMBER]: {
    search: "remember reading",
    summary: "Answered from four notes.",
    answer:
      "Your notes point to three things:\n\n" +
      "1. **Close the book and recall.** Answering from memory keeps more than reading again. [[Testing is a way of learning]]\n" +
      "2. **Come back later each time.** Every successful recall earns a longer wait. [[Gaps should grow]]\n" +
      "3. **Sleep on it.** What you learn in the evening settles at night. [[Sleep finishes the day's learning]]\n\n" +
      "One warning: a familiar page is easy to mistake for a known one. [[Rereading feels like knowing]]",
    notes_used: ["Testing is a way of learning", "Gaps should grow", "Sleep finishes the day's learning", "Rereading feels like knowing"],
  },
  [MORNING]: {
    search: "morning focus",
    summary: "Answered from two notes.",
    answer:
      "Two of your ideas answer this:\n\n" +
      "1. **Begin at the same time every day.** A fixed start needs no decision. [[A fixed start beats a perfect plan]]\n" +
      "2. **Keep the phone in another room.** A short interruption costs far more than its own minutes. [[Interruptions cost more than their length]]",
    notes_used: ["A fixed start beats a perfect plan", "Interruptions cost more than their length"],
  },
};

const ALL = Object.values(SOURCES).flatMap((s) => s.ideas);

/** The form a request asks for, filled in. */
function form(properties, text) {
  if (properties.summary) {
    const name = Object.keys(SOURCES).find((title) => text.includes(`Source: ${title}`));
    if (!name) throw new Error("No reply is written for this source.");
    const { summary, concepts, ideas } = SOURCES[name];
    return { summary, concepts, ideas: ideas.map(([idea]) => idea), questions: [] };
  }
  // Both other forms name the ideas as "- id 3: Title. Explanation".
  const asked = [...text.matchAll(/- id (\d+): (.+)/g)].map(([, id, line]) => {
    const [idea, judged] = ALL.find(([i]) => line.startsWith(i.title)) ?? [];
    return { id: Number(id), idea, judged };
  });
  if (properties.same) {
    return { same: [], ideas: asked.map(({ id, judged }) => ({ id, notes: [judged?.note, ...(judged?.links ?? []).map((l) => l.note)].filter(Boolean) })) };
  }
  return { ideas: asked.filter((a) => a.judged).map(({ id, judged }) => ({ id, ...judged })) };
}

/** The Assistant's next move: read a source, or look things up and answer. */
function turn(messages) {
  const text = messages.filter((m) => m.role === "user").map((m) => m.content).join("\n");
  const call = (name, args) => ({ content: "", tool_calls: [{ function: { name, arguments: args } }] });
  if (text.includes("Attached files")) return call("add_source", { instruction: text.split("\n\nAttached files")[0] });
  const done = messages.filter((m) => m.tool_calls?.length).length;
  const question = Object.keys(ANSWERS).find((q) => text.includes(q));
  if (!question) throw new Error("No answer is written for this question.");
  const { search, ...answer } = ANSWERS[question];
  if (done === 0) return call("search_notes", { query: search });
  if (done <= 2) return call("read_note", { path: `Ideas/${answer.notes_used[done - 1]}.md` });
  return call("finish", answer);
}

/** Starts it on a free port. `pace.ms` is how long each reply takes. */
export async function startModel() {
  const pace = { ms: 0 };
  const server = createServer(async (request, response) => {
    let body = "";
    for await (const part of request) body += part;
    const send = (value) => {
      response.writeHead(200, { "content-type": "application/x-ndjson" });
      response.end(`${JSON.stringify(value)}\n`);
    };
    try {
      if (request.url === "/api/tags") return send({ models: [{ name: "sample-model" }] });
      if (request.url === "/api/show") return send({ capabilities: ["completion", "tools"] });
      const { format, messages } = JSON.parse(body);
      await sleep(pace.ms);
      const text = messages.map((m) => m.content ?? "").join("\n");
      const message = format ? { content: JSON.stringify(form(format.properties, text)) } : turn(messages);
      send({ message: { role: "assistant", ...message }, done: true });
    } catch (e) {
      response.writeHead(500).end(JSON.stringify({ error: String(e.message ?? e) }));
    }
  });
  await new Promise((done) => server.listen(0, "127.0.0.1", done));
  return { url: `http://127.0.0.1:${server.address().port}`, pace, stop: () => server.close() };
}
