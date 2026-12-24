// The made-up second brain of the demo pictures and videos: the sample folder without the notes that
// exist only for tests, and with more to look at. People, books and findings are invented.
import { execFileSync } from "node:child_process";
import { mkdirSync, rmSync, utimesSync, writeFileSync } from "node:fs";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";

const DAY = 86_400_000;
const daysAgo = (n) => new Date(Date.now() - n * DAY);
const date = (n) => {
  const d = daysAgo(n);
  return `${d.getFullYear()}-${String(d.getMonth() + 1).padStart(2, "0")}-${String(d.getDate()).padStart(2, "0")}`;
};

const ONLY_FOR_TESTS = [
  "Books", "Journal", "Projects", "Broken frontmatter.md", "Long note.md", "Map.canvas",
  "Markdown tour.md", "Typed properties.md", "Concepts/Loop one.md", "Concepts/Loop two.md",
];

const list = (title, lines) => (lines?.length ? `\n## ${title}\n\n${lines.map((l) => `- ${l}`).join("\n")}\n` : "");

/** An idea note in the form Engram writes. `ago`: days since it was made. */
const idea = (name, { source, section, high, tags, ago, text, examples, steps, evidence, links = [] }) => ({
  path: `Ideas/${name}.md`,
  ago,
  text:
    `---\ntype: idea\nsource: "[[${source}]]"\nimportance: ${high ? "high" : "low"}\ncreated: ${date(ago)}\ntags: [${tags}]\n---\n${text}\n` +
    list("Examples", examples) + list("Action steps", steps) + list("Evidence", evidence) +
    list("Connections", [`Source: [[${source}]] (${section})`, ...links]),
});

/** A source with its ideas, and its text in the library, one block id per paragraph. */
const source = (name, { kind, author, ago, tags, summary, section, ideas, text }) => [
  {
    path: `Sources/${name}.md`,
    ago,
    text:
      `---\ntype: source\nkind: ${kind}\nauthor: ${author}\ncreated: ${date(ago)}\ntags: [source, ${tags}]\n---\n` +
      `Full text: [[${name} (text)]]\n\n## ${section}\n\n${summary}\n` + list("Ideas", ideas.map((i) => `[[${i}]]`)),
  },
  {
    path: `Sources/text/${name} (text).md`,
    ago,
    text: `---\ntype: source-text\nsource: "[[${name}]]"\n---\n## ${section}\n\n${text.map((p, i) => `${p} ^p${i + 1}`).join("\n\n")}\n`,
  },
];

const concept = (name, ago, tags, text, ideas) => ({
  path: `Concepts/${name}.md`,
  ago,
  text: `---\ntype: concept\ncreated: ${date(ago)}\ntags: [${tags}]\n---\n${text}\n` + list("Ideas", ideas.map((i) => `[[${i}]]`)),
});

const plain = (path, ago, text, head = "") => ({ path, ago, text: `${head ? `---\n${head}\n---\n` : ""}${text}\n` });

const FILES = [
  // Learning
  ...source("Desirable Difficulties", {
    kind: "book", author: "E. Example", ago: 40, tags: "learning", section: "Practice",
    summary: "Why practice that feels harder can keep longer: testing, spacing and mixing all slow the reader down and pay it back later.",
    ideas: ["Testing is a way of learning", "Mixing kinds of problems", "Rereading feels like knowing"],
    text: [
      "A test is usually seen as a measurement. Taking one also changes what is measured.",
      "Two groups of thirty students read the same chapter. The group that closed the book and wrote down what it remembered kept 61 percent a week later; the group that read it again kept 40.",
      "Problems of one kind in a row can be solved without first asking which kind they are.",
      "A page read twice looks familiar, and familiar is easily taken for known.",
    ],
  }),
  idea("Testing is a way of learning", {
    source: "Desirable Difficulties", section: "Practice", high: true, tags: "learning/memory", ago: 40,
    text: "Answering from memory strengthens what is recalled more than reading it again does. The effort of getting it back is what makes it stay.",
    examples: ["Closing the book and writing down the argument of a chapter."],
    steps: [
      "End each reading session with three questions from memory (planned, from the source) [[Desirable Difficulties (text)#^p1|passage]]",
      "Turn chapter headings into questions before reading (from Engram)",
    ],
    evidence: ["Study: Students who recalled a chapter kept 61 percent after a week, rereaders 40 [[Desirable Difficulties (text)#^p2|passage]]"],
    links: ["Concepts: [[Retrieval practice]]", "Supports: [[Spaced repetition]] (strong)"],
  }),
  idea("Mixing kinds of problems", {
    source: "Desirable Difficulties", section: "Practice", high: true, tags: "learning/practice", ago: 39,
    text: "Practice that mixes kinds of problems also trains telling them apart, which is the part a real situation asks for first.",
    examples: ["Exercises from three chapters in one sitting."],
    steps: ["Shuffle old and new exercises (done, from the source) [[Desirable Difficulties (text)#^p3|passage]]"],
    links: ["Concepts: [[Retrieval practice]], [[Effort]]", "Example of: [[Testing is a way of learning]] (medium)"],
  }),
  idea("Rereading feels like knowing", {
    source: "Desirable Difficulties", section: "Practice", high: false, tags: "learning/memory", ago: 39,
    text: "A familiar page is easy to mistake for a known one.",
    evidence: ["Quote: Familiar is easily taken for known [[Desirable Difficulties (text)#^p4|passage]]"],
    links: ["Contradicts: [[Testing is a way of learning]] (medium)"],
  }),
  ...source("Talk on Forgetting", {
    kind: "talk", author: "F. Placeholder", ago: 31, tags: "learning", section: "Timing",
    summary: "When to come back to something: just before it is gone, and a little later each time.",
    ideas: ["Gaps should grow", "Cramming buys a day"],
    text: [
      "Come back to it when you have almost lost it. Earlier is comfortable and does little.",
      "Each time you get it back, you have earned a longer wait.",
      "One long evening before the exam works for the exam. Ask again a month later.",
    ],
  }),
  idea("Gaps should grow", {
    source: "Talk on Forgetting", section: "Timing", high: true, tags: "learning/memory", ago: 31,
    text: "Each successful recall earns a longer wait before the next one.",
    steps: ["Keep the date of the next review with the note (from the source) [[Talk on Forgetting (text)#^p2|passage]]"],
    links: ["Applies to: [[Spaced repetition]] (strong)", "Supports: [[Testing is a way of learning]] (medium)"],
  }),
  idea("Cramming buys a day", {
    source: "Talk on Forgetting", section: "Timing", high: false, tags: "learning/memory", ago: 31,
    text: "Study massed the evening before lasts long enough for the exam and not much longer.",
    links: ["Contradicts: [[Gaps should grow]] (weak)"],
  }),
  // Focus
  ...source("The Quiet Morning", {
    kind: "book", author: "A. Example", ago: 24, tags: "focus", section: "Before noon",
    summary: "How a protected first hour changes the rest of the day, and what keeps breaking it.",
    ideas: ["A fixed start beats a perfect plan", "Interruptions cost more than their length", "Attention is spent before it is noticed"],
    text: [
      "People who began at the same time every day needed no resolve to begin. The clock did it for them.",
      "After a two-minute question it took the team, on average, eleven minutes to return to what they had been doing.",
      "By the time you feel tired, the good hour is already gone.",
      "Put the phone in another room. A drawer is not far enough.",
    ],
  }),
  idea("A fixed start beats a perfect plan", {
    source: "The Quiet Morning", section: "Before noon", high: true, tags: "focus/routine", ago: 24,
    text: "Starting at the same time every day takes the decision away, and the decision is what usually fails.",
    steps: ["Begin with the hardest task at 8:30 (planned, mine)"],
    links: ["Concepts: [[Habit]]"],
  }),
  idea("Interruptions cost more than their length", {
    source: "The Quiet Morning", section: "Before noon", high: true, tags: "focus/attention", ago: 23,
    text: "A short question breaks a long thought. What is lost is the way back, not the two minutes.",
    steps: ["Put the phone in another room (from the source) [[The Quiet Morning (text)#^p4|passage]]"],
    evidence: ["Figure: Eleven minutes to return after a two-minute question [[The Quiet Morning (text)#^p2|passage]]"],
    links: ["Concepts: [[Attention]]", "Supports: [[A fixed start beats a perfect plan]] (medium)"],
  }),
  idea("Attention is spent before it is noticed", {
    source: "The Quiet Morning", section: "Before noon", high: false, tags: "focus/attention", ago: 23,
    text: "Tiredness shows up after the good hour is over, so plan by the clock and not by the feeling.",
    links: ["Concepts: [[Attention]], [[Effort]]", "Supports: [[A fixed start beats a perfect plan]] (strong)"],
  }),
  // Sleep
  ...source("Field Notes on Sleep", {
    kind: "article", author: "B. Sample", ago: 15, tags: "sleep", section: "Nights",
    summary: "What a year of sleep diaries said about learning, bedtimes and screens.",
    ideas: ["Sleep finishes the day's learning", "A steady bedtime beats a long lie-in", "Late screens take the first hour of sleep"],
    text: [
      "Words learned in the evening were remembered better after a night than words learned in the morning after the same number of waking hours.",
      "The diaries with a steady bedtime reported fewer bad days than the diaries with long weekends in bed.",
      "Screens after ten moved the first hour of sleep, and that hour did not come back.",
    ],
  }),
  idea("Sleep finishes the day's learning", {
    source: "Field Notes on Sleep", section: "Nights", high: true, tags: "sleep/memory, learning/memory", ago: 15,
    text: "What was learned in the evening settles during the night. Studying late and sleeping less gives back what was gained.",
    steps: ["Review the day's notes for five minutes before bed (from Engram)"],
    evidence: ["Study: Words learned in the evening were kept better after a night [[Field Notes on Sleep (text)#^p1|passage]]"],
    links: ["Concepts: [[Consolidation]]", "Supports: [[Gaps should grow]] (medium)", "Contradicts: [[Cramming buys a day]] (medium)"],
  }),
  idea("A steady bedtime beats a long lie-in", {
    source: "Field Notes on Sleep", section: "Nights", high: true, tags: "sleep/routine", ago: 14,
    text: "The same bedtime every day does more for the week than catching up at the weekend.",
    steps: ["Lights out at 22:45 on weekdays (planned, mine)"],
    links: ["Concepts: [[Habit]]", "Example of: [[A fixed start beats a perfect plan]] (medium)"],
  }),
  idea("Late screens take the first hour of sleep", {
    source: "Field Notes on Sleep", section: "Nights", high: false, tags: "sleep/routine", ago: 14,
    text: "The hour lost to a screen is the deepest one, and it is not made up later.",
    links: ["Supports: [[A steady bedtime beats a long lie-in]] (weak)", "Applies to: [[Attention is spent before it is noticed]] (weak)"],
  }),
  // Garden
  ...source("Small Garden, Deep Soil", {
    kind: "book", author: "C. Placeholder", ago: 9, tags: "garden", section: "The first year",
    summary: "A first year on a balcony and two beds: soil before plants, and water less often.",
    ideas: ["Feed the soil, not the plant", "Water seldom and deeply", "Plant in waves for a longer harvest"],
    text: [
      "Feed the soil and it will feed the plant, long after you have forgotten to.",
      "A little water every day keeps the roots at the top, where the sun finds them.",
      "Sow a third now, a third in two weeks and a third in four.",
    ],
  }),
  idea("Feed the soil, not the plant", {
    source: "Small Garden, Deep Soil", section: "The first year", high: true, tags: "garden/soil", ago: 9,
    text: "Compost and cover last for years. Fertiliser lasts until the next rain.",
    steps: ["Start a compost box on the balcony (from the source) [[Small Garden, Deep Soil (text)#^p1|passage]]"],
    links: ["Concepts: [[Soil life]]"],
  }),
  idea("Water seldom and deeply", {
    source: "Small Garden, Deep Soil", section: "The first year", high: false, tags: "garden/water", ago: 9,
    text: "Rare, deep watering sends the roots down. A little every day keeps them at the surface.",
    links: ["Concepts: [[Soil life]]", "Supports: [[Feed the soil, not the plant]] (medium)"],
  }),
  idea("Plant in waves for a longer harvest", {
    source: "Small Garden, Deep Soil", section: "The first year", high: false, tags: "garden/planning", ago: 8,
    text: "Sowing a third at a time spreads the harvest, the way spacing spreads practice.",
    links: ["Example of: [[Spaced repetition]] (weak)", "Supports: [[Feed the soil, not the plant]] (weak)"],
  }),
  concept("Spaced repetition", 41, "learning/memory", "Reviewing at growing intervals keeps more than reviewing all at once. See [[Effort]].",
    ["Testing is a way of learning", "Gaps should grow", "Plant in waves for a longer harvest"]),
  concept("Retrieval practice", 40, "learning/memory", "Bringing something to mind without looking it up.", ["Testing is a way of learning", "Mixing kinds of problems"]),
  concept("Effort", 40, "learning", "Effortful recall beats easy rereading. Related: [[Spaced repetition]].", ["Mixing kinds of problems", "Attention is spent before it is noticed"]),
  concept("Attention", 24, "focus/attention", "What you can keep on one thing before it wanders.", ["Interruptions cost more than their length", "Attention is spent before it is noticed"]),
  concept("Habit", 24, "focus/routine", "Something done without deciding to do it.", ["A fixed start beats a perfect plan", "A steady bedtime beats a long lie-in"]),
  concept("Consolidation", 15, "sleep/memory", "New memories settling into place, mostly at night.", ["Sleep finishes the day's learning"]),
  concept("Soil life", 9, "garden/soil", "Everything below ground that feeds the plant.", ["Feed the soil, not the plant", "Water seldom and deeply"]),
  plain("Questions/How long should the first gap be.md", 30, "The talk says gaps should grow and gives no first one. See [[Gaps should grow]].", `type: question\nanswered: false\ncreated: ${date(30)}\ntags: [learning/memory]`),
  plain("Questions/Does music help or hurt focus.md", 12, "Works for tidying, not for writing. Compare with [[Interruptions cost more than their length]].", `type: question\nanswered: false\ncreated: ${date(12)}\ntags: [focus/attention]`),
  plain("Questions/Why does testing help.md", 38, "## Answer\n\nRecalling takes effort, and the effort strengthens what is recalled.\n\n## Notes used\n\n- [[Testing is a way of learning]]\n- [[Effort]]", `type: question\nanswered: true\ncreated: ${date(38)}\ntags: [learning/memory]`),
  plain("Notes/Reading habits.md", 20, "Thoughts on how I read.\n\n- Mornings go better than evenings.\n- Take [[Testing is a way of learning]] to the reading club.", `type: note\ncreated: ${date(20)}\ntags: [learning]`),
  plain("Notes/Exam plan.md", 6, "The language exam is in five weeks.\n\n- [ ] Ten minutes of recall every evening, see [[Gaps should grow]]\n- [ ] Two old exams with the book closed\n- [ ] Speak with Robin on Thursdays", `type: note\ncreated: ${date(6)}\ntags: [learning/practice]`),
  plain("Notes/Balcony plan.md", 5, "Two boxes, one chair, tomatoes on the sunny side. Compost first, see [[Feed the soil, not the plant]].\n\n- [x] Measure the boxes\n- [ ] Buy seeds", `type: note\ncreated: ${date(5)}\ntags: [garden/planning]`),
  plain(`Journal/${date(3)}.md`, 3, "## Notes\n\nStarted at 8:30 three days in a row. [[A fixed start beats a perfect plan]] holds so far.", `type: journal\ncreated: ${date(3)}`),
  plain(`Journal/${date(1)}.md`, 1, "## Notes\n\nTried [[Mixing kinds of problems]] on last month's exercises. It was slower and I remembered more.", `type: journal\ncreated: ${date(1)}`),
  { path: "Boards/How memory works.canvas", ago: 4, text: JSON.stringify(board(), null, 2) },
];

/** A finished board: one question, what supports the answer, and what speaks against it. */
function board() {
  const file = (id, name, x, y, color, height = 200) => ({ id, type: "file", file: `Ideas/${name}.md`, x, y, width: 300, height, color });
  const line = (id, from, fromSide, to, toSide, label, color) => ({ id, fromNode: from, fromSide, toNode: to, toSide, label, color });
  return {
    nodes: [
      { id: "for", type: "group", x: 380, y: -320, width: 720, height: 560, label: "What makes it stay", color: "4" },
      { id: "against", type: "group", x: 380, y: 300, width: 720, height: 270, label: "What only feels like it", color: "1" },
      { id: "q", type: "text", x: -40, y: -60, width: 300, height: 150, color: "6", text: "# Why do some things stay?\n\nCollected from three sources." },
      file("test", "Testing is a way of learning", 410, -270, "4"),
      file("gaps", "Gaps should grow", 770, -270, "4"),
      file("sleep", "Sleep finishes the day's learning", 410, 0, "4"),
      file("reread", "Rereading feels like knowing", 410, 340, "1", 180),
      file("cram", "Cramming buys a day", 770, 340, "1", 180),
    ],
    edges: [
      line("e1", "q", "right", "test", "left", "because", "4"),
      line("e2", "gaps", "bottom", "sleep", "right", "needs nights", "4"),
      line("e3", "q", "bottom", "reread", "left", "not because", "1"),
    ],
  };
}

/** Writes the folder afresh and returns its path. */
export function writeNotes(folder) {
  const made = execFileSync(process.execPath, [fileURLToPath(new URL("../sample-vault.mjs", import.meta.url)), folder], { encoding: "utf8" }).trim();
  for (const name of ONLY_FOR_TESTS) rmSync(join(made, name), { recursive: true, force: true });
  for (const { path, ago, text } of FILES) {
    const file = join(made, path);
    mkdirSync(dirname(file), { recursive: true });
    writeFileSync(file, text);
    utimesSync(file, daysAgo(ago), daysAgo(ago));
  }
  return made;
}
