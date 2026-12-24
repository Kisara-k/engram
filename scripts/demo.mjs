// The demo pictures, sheets and videos of Engram, made into demo/ (git-ignored): `pnpm demo`, or
// `pnpm demo graph` for only the items with "graph" in their name. How to write scenes:
// Tooling/demo-media/README.md. The app runs on made-up notes (demo/notes.mjs) with a scripted model
// (demo/model.mjs); it starts and stops by itself (demo/app.mjs).
import { demo } from "../../../Tooling/demo-media/demo.mjs";
import { PORT, startApp } from "./demo/app.mjs";
import { ARTICLE, MORNING, REMEMBER } from "./demo/model.mjs";

const app = await startApp();

/** The app's window, started afresh and drawn at one size whatever its own is. */
const match = async (page) => {
  if (!page.url().includes("localhost:1430")) return false;
  const session = await page.context().newCDPSession(page);
  await session.send("Emulation.setDeviceMetricsOverride", { width: 1280, height: 800, deviceScaleFactor: 2, mobile: false });
  await page.reload();
  await page.getByRole("heading", { name: "Home" }).waitFor();
  return true;
};

// Where things are.
const button = (name, exact = true) => (page) => page.getByRole("button", { name, exact }).first();
const text = (words, exact = true) => (page) => page.getByText(words, { exact }).first();
const rail = (name) => (page) => page.getByRole("navigation", { name: "Second brain" }).getByRole("button", { name, exact: true });
const section = (name) => (page) => page.getByRole("region", { name, exact: true });
const editor = (page) => page.locator(".cm-content").first();
const card = (n) => (page) => page.locator(".react-flow__node").nth(n);

/** Moves the pointer off the controls, so that no hint covers them. */
const rest = (page) => page.mouse.move(760, 797);
const go = (name) => async (page) => {
  await rail(name)(page).click();
  await rest(page);
};
/** Opens an item by its name, the way Ctrl+K does. */
const open = (name) => async (page) => {
  await page.keyboard.press("Control+k");
  await page.keyboard.insertText(name);
  await page.getByRole("option", { name }).first().click();
  await page.locator(".note-title, .react-flow__node").first().waitFor();
  await rest(page);
};

/** Where a note's dot is. The graph is one drawing, so it is asked with the pointer's own events. */
const dot = (page, name) =>
  page.evaluate(async (name) => {
    const canvas = document.querySelector(".graph-canvas");
    const box = canvas.getBoundingClientRect();
    const point = (x, y) => canvas.dispatchEvent(new MouseEvent("mousemove", { clientX: x, clientY: y, bubbles: true }));
    let last = "";
    for (let y = box.top + 4; y < box.bottom; y += 5) {
      for (let x = box.left + 4; x < box.right; x += 5) {
        point(x, y);
        const at = canvas.style.cursor === "pointer" ? "on" : "";
        if (at && at !== last) {
          await new Promise((done) => setTimeout(done, 0));
          if (document.querySelector(".graph-info").textContent.startsWith(name)) {
            canvas.dispatchEvent(new MouseEvent("mouseleave"));
            return { x: x + 3, y: y + 3 };
          }
        }
        last = at;
      }
    }
    throw new Error(`"${name}" is not in the graph`);
  }, name);

const glide = (page, x, y) => page.mouse.move(x, y, { steps: 18 });
async function drag(page, from, to) {
  await glide(page, from.x, from.y);
  await page.mouse.down();
  await page.mouse.move(to.x, to.y, { steps: 25 });
  await page.mouse.up();
}

const options = {
  app: "Engram",
  about: "A second brain on your own computer: what you read and think, as linked notes in one folder of plain Markdown.",
  root: new URL("..", import.meta.url),
  cdp: { port: PORT, match },
};

async function pictures(d) {
  await d.picture("50-home", {
    title: "Start the day with what needs you",
    text: "Home shows what waits for a decision, what was added lately and which ideas you have not looked at for long. Sample data.",
    before: rest,
    notes: [
      { at: rail("Add a source"), text: "Bring in a book chapter, an article or a transcript." },
      { at: button("Review"), text: "A source was read. Nothing is saved until you have looked at its ideas." },
      { at: button("Undo", false), text: "Takes back everything this source added, in one go." },
      { at: section("Worth revisiting"), text: "Important ideas, the longest untouched first. A short daily review." },
      { at: section("Open questions"), text: "Questions you wrote down and have not answered yet." },
      { at: button("Find or ask"), text: "Ctrl+K finds any note, or hands your question to the Assistant." },
    ],
  });

  await d.picture("51-idea", {
    title: "Read one idea with all it rests on",
    text: "Every idea is a note of its own: the claim, what to do with it, what supports it and what it connects to. Sample data.",
    before: open("Testing is a way of learning"),
    notes: [
      { at: (p) => p.locator(".note-column").first().getByText("Desirable Difficulties").first(), text: "The source it came from, one click away." },
      { at: editor, text: "Your text. Write in it at any time; it saves by itself." },
      { at: (p) => p.locator(".entry").first(), text: "Something to do, with its state. \"passage\" opens the exact place in the source." },
      { at: (p) => p.locator(".entry").nth(2), text: "What the claim is based on, also linked to its passage." },
      { at: (p) => p.getByRole("complementary", { name: "Connections" }), text: "Which notes and boards point here, found without any filing." },
      { at: (p) => p.getByRole("group", { name: "View" }), text: "Write, see the plain Markdown, or just read." },
    ],
  });

  await d.picture("52-review", {
    title: "Decide what enters your second brain",
    text: "After a source is read, its ideas are listed by importance and compared with your notes. You keep what you want. Sample data.",
    before: async (page) => {
      await button("Review")(page).click();
      await page.getByRole("heading", { name: /^Review/ }).waitFor();
      await rest(page);
    },
    notes: [
      { at: (p) => p.locator(".review-idea").first().getByRole("checkbox").first(), text: "Ticked ideas are saved. Important ones are ticked for you." },
      { at: (p) => p.locator(".review-idea").first().getByRole("combobox", { name: "Place" }), text: "A new note, or an addition to one you already have." },
      { at: (p) => p.locator(".review-topic").first(), text: "The topic it is filed under. Change it here." },
      { at: (p) => p.locator(".review-ties").first(), text: "The link it will get to a note of yours, and how strong it is." },
      { at: (p) => p.locator(".idea-quote").first(), text: "The words of the source, so you can check the idea." },
      { at: button("Save selected", false), text: "Only now is anything written. It can still be undone later." },
    ],
  });

  await d.picture("53-ideas", {
    title: "Go through your ideas as a table",
    text: "Sources, ideas, notes and boards are lists you can sort, filter and group like a small database. Sample data.",
    before: go("Ideas"),
    notes: [
      { at: (p) => p.getByRole("columnheader").nth(1), text: "Click a heading to sort. Important ideas come first." },
      { at: (p) => p.getByRole("toolbar", { name: "Arrange" }), text: "Cards instead of rows, sorting, filters, groups and columns." },
      { at: (p) => p.getByRole("grid").getByText("The Quiet Morning").first(), text: "Where the idea came from. Opens the source." },
      { at: (p) => p.getByRole("grid").getByText("#sleep/memory").first(), text: "Topics are tags. An idea can have several." },
    ],
  });

  await d.picture("54-briefing", {
    title: "Get the whole picture of a topic",
    text: "A briefing gathers everything your notes say about one topic. It is put together from the notes, without AI. Sample data.",
    before: async (page) => {
      await go("Topics")(page);
      await page.getByText("learning", { exact: true }).first().click();
      await button("Briefing")(page).click();
      await page.getByText("Main ideas").waitFor();
      await rest(page);
    },
    notes: [
      { at: (p) => p.locator(".brief-ideas").first(), text: "The main ideas, the important ones first, each with its source." },
      { at: (p) => p.locator(".entry-list").first(), text: "What to do next. Further down: what you planned, what contradicts and the evidence." },
    ],
  });

  await d.picture("55-action-steps", {
    title: "Turn advice into something you do",
    text: "Every action step from every source, in one list. The change is written into the note of the idea. Sample data.",
    before: go("Action steps"),
    notes: [
      { at: (p) => p.getByRole("combobox", { name: /^State of/ }).first(), text: "Suggested, planned, done or dropped." },
      { at: (p) => p.locator(".entry-facts").nth(2), text: "Why it is here: the idea, the source and the passage that says so." },
      { at: (p) => p.locator(".action-filters").getByRole("combobox").nth(1), text: "Also show what is done. Beside it: one topic, or only your own steps." },
      { at: button("Evidence"), text: "The same list for studies, figures and quotes." },
    ],
  });

  await d.picture("56-board", {
    title: "Lay out an argument",
    text: "A board is a free surface for your notes. The cards are the notes themselves, not copies. Sample data.",
    settle: 1500,
    before: open("How memory works"),
    notes: [
      { at: card(2), text: "A question or thought, typed on the board." },
      { at: card(3), text: "A note of yours. Change the note and the card changes." },
      { at: text("What only feels like it"), text: "Groups keep together what belongs together." },
      { at: (p) => p.getByRole("toolbar", { name: "Board tools" }), text: "Add text, notes, links and pictures, colour and align them." },
      { at: text("needs nights"), text: "Lines can say what they mean." },
    ],
  });

  await d.picture("57-history", {
    title: "See and undo every change",
    text: "Whatever you or the AI changed is listed, and every entry can be taken back. Sample data.",
    before: async (page) => {
      await go("History")(page);
      await page.locator(".stage").getByRole("button", { expanded: false }).last().click();
      await rest(page);
    },
    notes: [
      { at: text("Exam plan"), text: "What changed. Opens the note." },
      { at: (p) => p.getByText(/Engram's AI/).first(), text: "Who did it: you or Engram's AI, and how many notes it touched." },
      { at: (p) => p.locator(".stage").getByRole("button", { name: /Undo/ }).first(), text: "Takes back this change and keeps what you wrote afterwards." },
    ],
  });

  await d.picture("58-health", {
    title: "Find loose ends",
    text: "Health lists what got lost: notes nothing links to, broken links, empty notes, notes without a topic. Sample data.",
    before: go("Health"),
    notes: [
      { at: button("Look for doubles"), text: "Asks the AI for ideas that say the same. Nothing changes until you accept it." },
      { at: (p) => p.locator(".stage").getByText("Exam plan").first(), text: "A note without any link. Open it and connect it." },
    ],
  });
}

async function sheets(d) {
  const stage = (p) => p.locator(".stage");

  await d.steps(
    "30-ask",
    { title: "Ask your notes a question", text: "The Assistant answers from what you have written down and names the notes it used. Sample data.", crop: stage },
    async (page, step) => {
      await go("Assistant")(page);
      const box = page.locator(".ask-box");
      await box.locator(".cm-content").click();
      await page.keyboard.insertText(REMEMBER);
      await step("Open the Assistant and type your question.", { at: box });
      await button("Send")(page).click();
      await rest(page);
      await page.getByRole("status").filter({ hasText: /Working|Running|Searching|Reading/i }).first().waitFor({ timeout: 4000 }).catch(() => {});
      await step("It searches and reads your notes. You can go on working.", { at: (p) => p.locator(".assistant-request").first() });
      await button("Save as note", false)(page).waitFor();
      await step("The answer links to every note it comes from.", { at: (p) => p.locator(".assistant-request .reader").nth(1) });
      await button("Save as note", false)(page).click();
      await button("Open saved note")(page).click();
      await page.locator(".note-title").waitFor();
      await rest(page);
      await step("Save it, and it becomes a question note you can find and link.", { at: (p) => p.locator(".note-title") });
    },
  );

  await d.steps(
    "31-restore",
    { title: "Get back a text you lost", text: "Engram keeps the earlier versions of every note, outside the folder. Sample data.", crop: stage },
    async (page, step) => {
      await open("Exam plan")(page);
      await step("The plan was overwritten. Press Earlier versions.", { at: button("Earlier versions") });
      await button("Earlier versions")(page).click();
      const dialog = page.getByRole("dialog");
      await dialog.waitFor();
      await rest(page);
      await step("Pick a version on the left and read it on the right.", { at: (p) => p.locator(".history-text") });
      await step("Press Restore this version.", { at: button("Restore this version") });
      await button("Restore this version")(page).click();
      await dialog.waitFor({ state: "hidden" });
      await rest(page);
      await step("The old text is back. The other version stays in the list too.", { at: editor });
    },
  );

  await d.steps(
    "32-jot",
    { title: "Jot something down before it is gone", text: "One line on Home is enough. It goes into today's journal, with its links. Sample data.", crop: stage },
    async (page, step) => {
      const box = page.locator(".capture");
      await box.locator(".cm-content").click();
      await page.keyboard.insertText("Two minutes of recall on the train worked. Try it for a week, see [[Gaps should grow]].");
      await step("On Home, type the thought and press Enter.", { at: box });
      await page.keyboard.press("Enter");
      const opener = page.getByRole("button", { name: "Open", exact: true });
      await opener.waitFor();
      await step("It is saved. Press Open to see it.", { at: opener });
      await opener.click();
      await page.locator(".note-title").waitFor();
      await rest(page);
      await step("It stands in today's journal entry.", { at: editor });
      await open("Gaps should grow")(page);
      await step("The idea you named shows the entry under Connections.", { at: (p) => p.getByRole("complementary", { name: "Connections" }) });
    },
  );
}

async function videos(d) {
  await d.video(
    "10-overview",
    { title: "What Engram is for", text: "Keep what you read and think, see how it connects, and find it again. Sample data." },
    async (v) => {
      await v.say("Engram is your second brain: linked notes on your computer");
      await v.hover(section("Worth revisiting"));
      await v.say("Home shows what waits for you and what is worth another look");
      await v.click(rail("Sources"));
      await v.say("Sources are the books, articles and talks you added");
      await v.click(text("Desirable Difficulties"));
      await v.say("Each source is broken down into its ideas");
      await v.click((p) => p.locator(".note-below").getByText("Testing is a way of learning").first());
      await rest(v.page);
      await v.say("An idea has its own page, with steps to take and evidence");
      await v.click(rail("Graph"));
      await v.say("The graph shows how everything connects");
      await v.click(rail("Boards"));
      await v.click(text("How memory works"));
      await v.wait(600);
      await v.say("On a board you lay out an argument from your notes");
      await v.click(rail("Assistant"));
      await v.say("And you can ask. The answer comes from your own notes");
      await v.page.locator(".ask-box .cm-content").click();
      await v.page.keyboard.type(MORNING, { delay: 15 });
      await v.press("Enter");
      await v.page.locator(".assistant-request").first().getByRole("button", { name: "Save as note" }).waitFor();
      await rest(v.page);
      await v.say("It names every note it used");
      await v.wait(600);
      await v.say("All of it is plain Markdown in one folder that belongs to you");
    },
  );

  await d.video(
    "11-write",
    { title: "Write a note and link it", text: "Links are made while you type. No folders to choose, no saving. Sample data." },
    async (v) => {
      const p = v.page;
      await v.say("Press Ctrl+N and give the note a name");
      await v.press("Control+n");
      await p.keyboard.type("Better evenings", { delay: 60 });
      await v.wait(400);
      await v.press("Enter");
      await p.locator(".note-title").waitFor();
      await v.click(editor);
      await v.say("Type. Two square brackets link another note");
      await p.keyboard.type("Ten minutes of recall after dinner, because ", { delay: 40 });
      await p.keyboard.type("[[Gaps", { delay: 140 });
      await v.wait(900);
      await v.press("Enter");
      await v.say("A # files it under a topic you already use");
      await p.keyboard.type(". #learning/me", { delay: 110 });
      await v.wait(900);
      await v.press("Enter");
      await v.wait(900);
      await v.say("It saves by itself. Ctrl+click opens the link");
      await v.click((q) => editor(q).getByText("Gaps should grow"), { modifiers: ["Control"] });
      await p.locator('.note-title[value="Gaps should grow"]').waitFor();
      await rest(p);
      await v.wait(500);
      await v.say("The idea already knows about your new note");
      await v.hover((q) => q.getByRole("complementary", { name: "Connections" }).getByText("Better evenings"));
      await v.wait(1200);
    },
  );

  // Looking for a dot makes the graph flicker, so it is done before the recording. The graph settles
  // in the same places every time.
  let idea, next;
  const topic = async (page) => {
    await button("Filters and colours")(page).click();
    await page.getByRole("combobox", { name: "Topic" }).click();
    await page.getByRole("option", { name: "learning", exact: true }).click();
    await page.waitForTimeout(1800);
  };
  const look = async (page) => {
    await go("Graph")(page);
    await page.waitForTimeout(2200);
    idea = await dot(page, "Testing is a way of learning");
    await topic(page);
    next = await dot(page, "Sleep finishes the day's learning");
    await go("Home")(page);
    await go("Graph")(page);
    await page.waitForTimeout(2200);
  };
  await d.video(
    "13-graph",
    { title: "See how your ideas connect", text: "Find the notes that hold a topic together, and the ones that stand alone. Sample data.", before: look },
    async (v) => {
      const p = v.page;
      await v.say("Every dot is a note, every line a link. The colour is its kind");
      await v.wait(900);
      await v.say("Point at a note to see only what it is connected to");
      await glide(p, idea.x, idea.y);
      await v.wait(2200);
      await v.say("Filters narrow it down, for example to one topic");
      await v.click(button("Filters and colours"));
      await v.click((q) => q.getByRole("combobox", { name: "Topic" }));
      await v.click((q) => q.getByRole("option", { name: "learning", exact: true }));
      await v.wait(1800);
      await v.say("Click a dot to open its note");
      await glide(p, next.x, next.y);
      await v.wait(900);
      await p.mouse.click(next.x, next.y);
      await p.locator(".note-title").waitFor();
      await v.wait(1800);
      await v.click(rail("Graph"));
      await v.wait(900);
      await v.say("Or show only the surroundings of the note you just read");
      await v.click(button("Filters and colours"));
      await v.click(button("Around last note"));
      await v.wait(2500);
    },
  );

  await d.video(
    "14-board",
    { title: "Lay out a plan on a board", text: "Start with a question, bring in the notes that answer it, and connect them. Sample data.", before: go("Boards") },
    async (v) => {
      const p = v.page;
      const box = (n) => card(n)(p).boundingBox();
      const add = async (name) => {
        await v.click(button("Add note"));
        await p.keyboard.type(name, { delay: 60 });
        await v.wait(500);
        await v.press("Enter");
      };
      const place = async (n, x, y) => {
        const b = await box(n);
        await drag(p, { x: b.x + 120, y: b.y + 14 }, { x: x + 120, y: y + 14 });
        await v.wait(600);
      };
      await v.say("Make a new board");
      await v.click(button("New board"));
      await p.keyboard.type("Ready for the exam", { delay: 50 });
      await v.press("Enter");
      await v.wait(600);
      await v.say("Add a card for the question");
      await v.click(button("Add text card"));
      await p.keyboard.type("What works in five weeks?", { delay: 45 });
      await v.press("Escape");
      await place(0, 270, 330);
      await v.say("Add notes you already have, and drag them into place");
      await add("Testing is");
      await place(1, 760, 175);
      await add("Gaps should");
      await place(2, 760, 430);
      await v.say("Pull a line from one card to another");
      for (const n of [1, 2]) {
        const q = await box(0), t = await box(n);
        await p.mouse.click(q.x + 60, q.y + 95);
        await v.wait(300);
        await drag(p, { x: q.x + q.width, y: q.y + q.height / 2 }, { x: t.x + 3, y: t.y + t.height / 2 });
        await v.wait(700);
      }
      await p.mouse.click(620, 640);
      await rest(p);
      await v.say("The cards are your notes. The board is saved as you go");
    },
  );

  await d.video(
    "15-find",
    { title: "Find something again", text: "By name, by a word in the text, or in the full text of what you have read. Sample data." },
    async (v) => {
      const p = v.page;
      await v.say("Press Ctrl+K anywhere and type what you remember");
      await v.press("Control+k");
      await p.keyboard.type("bedtime", { delay: 110 });
      await v.wait(1600);
      await v.say("Enter opens the best match");
      await v.press("Enter");
      await p.locator(".note-title").waitFor();
      await v.wait(1500);
      await v.say("You remember only a word from a book? Search the library");
      await v.press("Control+k");
      await p.keyboard.type("average", { delay: 110 });
      await v.wait(900);
      while (!(await p.getByRole("option", { name: "Search the library", selected: true }).count())) await v.press("ArrowDown");
      await v.press("Enter");
      await v.wait(1500);
      await v.say("The text you added opens at that passage");
      await v.press("Enter");
      await p.locator(".note-title").waitFor();
      await v.wait(2600);
    },
  );

  await d.video(
    "12-add-source",
    { title: "Turn an article into ideas", text: "Paste a text, let the AI find its ideas, and decide what you keep. Sample data." },
    async (v) => {
      const p = v.page;
      const scroll = async (at) => {
        await at.evaluate((el) => el.scrollIntoView({ behavior: "smooth", block: "center" }));
        await v.wait(1100);
      };
      const idea = (n) => p.locator(".review-idea").nth(n);
      await v.click(rail("Add a source"));
      await v.say("Drop a file, or paste a text");
      await v.fill((q) => q.getByLabel("Title"), ARTICLE.title);
      await v.click((q) => q.getByRole("textbox", { name: "Text", exact: true }));
      await p.keyboard.insertText(ARTICLE.text);
      await v.wait(900);
      await scroll(p.getByText("Kind of source"));
      await v.say("Say what you want from it, then add it");
      await v.click(button("Add source"));
      await v.say("The AI reads it and compares each idea with your notes");
      const review = (q) => q.locator(".assistant-request").first().getByRole("button", { name: "Review", exact: true });
      await review(p).waitFor();
      await v.wait(800);
      await v.say("Nothing is saved yet. Look at what it found");
      await v.click(review);
      await rest(p);
      await v.wait(600);
      await v.say("Each idea comes with steps, evidence and links to your notes");
      await scroll(idea(0));
      await v.wait(700);
      await scroll(idea(1));
      await v.say("This one belongs to a note you already have");
      await scroll(idea(2));
      await v.say("Tick what you want to keep");
      await v.click((q) => q.getByRole("checkbox", { name: "Keep: Explaining to someone shows what is not understood" }));
      await v.click(button("Save selected", false));
      await p.getByRole("button", { name: "Open the source note" }).waitFor();
      await rest(p);
      await v.wait(500);
      await v.say("New ideas are saved, and your own notes have grown");
      await v.click(button("Open the source note"));
      await rest(p);
      await v.say("The source lists its ideas and keeps the full text");
      await v.wait(800);
    },
  );
}

try {
  await demo(options, async (d) => {
    await pictures(d);
    await sheets(d);
    // Last: a recording leaves its drawn pointer in the window.
    await videos(d);
  });
} finally {
  await app.stop();
}
