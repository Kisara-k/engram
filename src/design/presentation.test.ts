/// <reference types="node" />
// The mechanical half of the presentation system (SPEC AC31, docs/DESIGN.md "Checks"): style sheets
// use sizes, weights, distances and colours only through the tokens of tokens.css, component code
// holds no size, weight or colour literal, and no shown text has an em dash or calls the second brain
// a "vault" (the internal name). It reads the sources, so a new file is checked without being listed
// anywhere.
import { readdirSync, readFileSync } from "node:fs";
import { join, relative } from "node:path";
import { fileURLToPath } from "node:url";
import { describe, expect, it } from "vitest";

const SRC = fileURLToPath(new URL("../", import.meta.url));
const TOKENS = "design/tokens.css";

/**
 * Everything the check lets through. Add to this list only what docs/DESIGN.md or the plan allows.
 * `rules` names the rules that are off ("all" for the whole file).
 */
const EXCEPTIONS: { path: RegExp; rules: "all" | string[]; why: string }[] = [
  {
    path: /^design\/tokens\.css$/,
    rules: "all",
    why: "the token file is where the raw values are written",
  },
  {
    path: /^agent-kit\//,
    rules: "all",
    why: "the shared library's Models page is styled only through its --ak variables",
  },
  { path: /\.test\.tsx?$/, rules: "all", why: "tests show nothing to the user" },
  {
    path: /^features\/settings\/SettingsDialog\.tsx$/,
    rules: ["colour"],
    why: "the default values of the two adjustable colours are data for the colour inputs",
  },
];

interface Finding {
  rule: string;
  line: number;
  text: string;
}

const NAMED =
  "white|black|red|green|blue|yellow|orange|purple|pink|gray|grey|silver|navy|teal|aqua|cyan|magenta|lime|maroon|olive|brown|gold|violet|indigo|crimson|coral|salmon|orchid|plum|tan|beige|ivory|khaki|Canvas|CanvasText|GrayText|Highlight|HighlightText|LinkText|ButtonFace|ButtonText";
const COLOUR_VALUE = new RegExp(
  `#[0-9a-fA-F]{3,8}\\b|%23[0-9a-fA-F]{3,8}\\b|\\b(?:rgba?|hsla?|hwb|lab|lch|oklab|oklch)\\(|(?<![-\\w.])(?:${NAMED})(?![-\\w(.])`,
);

const only = (value: string, allowed: RegExp) => allowed.test(value.replace(/\s*!important$/, ""));
/** Removes what a distance may be made of; anything left over is a literal. */
const leftOfDistance = (value: string) =>
  value
    .replace(/!important/, "")
    .replace(/var\(--(?:sp-[1-8]|edge|gap-p|gap-h|gap-h-small|overlay-top|tail|tail-source)\)/g, "")
    .replace(/var\(--depth(?:, 0)?\)/g, "")
    .replace(/calc|auto|inherit|(?<![\w.])-?[01](?![\w.%])|[()*+/\s-]/g, "");

/** What each property may hold. A property not listed is checked for colours only. */
const RULES: [property: RegExp, rule: string, ok: (value: string) => boolean][] = [
  [/^font-size$/, "size", (v) => only(v, /^(var\(--fs-[\w-]+\)|inherit)$/)],
  [/^font$/, "size", (v) => only(v, /^inherit$/)],
  [/^line-height$/, "size", (v) => only(v, /^(var\(--lh-[\w-]+\)|inherit)$/)],
  [/^font-weight$/, "weight", (v) => only(v, /^(var\(--fw-(regular|medium|semibold)\)|inherit)$/)],
  [/^font-family$/, "family", (v) => only(v, /^(var\(--ff-ui\)|var\(--mono\)|inherit)$/)],
  [/^letter-spacing$/, "spacing-of-letters", (v) => only(v, /^(var\(--ls-tight\)|inherit)$/)],
  [/^text-transform$/, "capitals", (v) => only(v, /^(none|inherit)$/)],
  [/^(padding|margin)(-[a-z-]+)?$|^(row-|column-)?gap$/, "distance", (v) => leftOfDistance(v) === ""],
  [/^border(-[a-z]+)*-radius$/, "radius", (v) => only(v, /^((var\(--radius[\w-]*\)|0|50%|inherit)\s*)+$/)],
];

/** Replaces comments with blanks, keeping the line numbers. */
const blank = (source: string, comments: RegExp) =>
  source.replace(comments, (all, keep: string | undefined) => (keep ?? "") + all.replace(/[^\n]/g, " "));
const lineAt = (source: string, index: number) => source.slice(0, index).split("\n").length;

function checkCss(source: string): Finding[] {
  const code = blank(source, /\/\*[\s\S]*?\*\//g);
  const found: Finding[] = [];
  // A declaration stands after `{` or `;` and ends before `;` or `}`; a selector ends in `{`.
  for (const m of code.matchAll(/(?<=[{;]\s*)(-{0,2}[a-zA-Z][\w-]*)\s*:\s*([^;{}]+)(?=[;}])/g)) {
    const [text, property, raw] = m;
    const value = raw.trim().replace(/\s+/g, " ");
    const add = (rule: string) => found.push({ rule, line: lineAt(code, m.index), text });
    if (COLOUR_VALUE.test(value.replace(/var\([^()]*\)/g, ""))) add("colour");
    for (const [name, rule, ok] of RULES) if (name.test(property) && !ok(value)) add(rule);
  }
  return found;
}

/** Component code: no literal of a colour, a type size, a weight or a distance. */
const CODE_RULES: [rule: string, pattern: RegExp][] = [
  ["colour", /["'`]#(?:[0-9a-fA-F]{3}){1,2}(?:[0-9a-fA-F]{2})?["'`]|\b(?:rgba?|hsla?|oklch|oklab)\(/g],
  [
    "colour",
    new RegExp(
      `\\b(?:color|background(?:Color)?|borderColor|fill|stroke|fillStyle|strokeStyle)\\s*[:=]\\s*["'\`](?:${NAMED})\\b`,
      "g",
    ),
  ],
  ["size", /\b(?:fontSize|lineHeight|letterSpacing|fontFamily|font)\s*[:=]\s*["'`{]?\s*[\d."]/g],
  ["size", /(?<![\w.#-])\d*\.?\d+(?:px|rem|em|pt)\b/g],
  ["weight", /\bfontWeight\b|\bfont\s*=\s*[^;\n]*\b(?:bold|bolder|[1-9]00)\b/g],
];

/**
 * Distances in component files only: a `.ts` module may hold widths that are data (the size of a
 * canvas card), and `width` and `height` count only inside a `style` attribute.
 */
const MARKUP_RULES: typeof CODE_RULES = [
  [
    "distance",
    /\b(?:padding|margin)[A-Z]?[a-z]*\s*:\s*["'`]?-?[1-9]|\b(?:gap|borderRadius)\s*:\s*["'`]?[1-9]/g,
  ],
  ["distance", /(?<=style=\{\{[^}]*)\b(?:(?:min|max)?[wW]idth|(?:min|max)?[hH]eight)\s*:\s*["'`]?[1-9]/g],
];

function checkCode(source: string, markup: boolean): Finding[] {
  // A `//` inside an address follows a colon or a slash, so it is not taken for a comment.
  const code = blank(source, /\/\*[\s\S]*?\*\/|(^|[^:/\\"'`])\/\/.*$/gm);
  const found: Finding[] = [];
  for (const [rule, pattern] of markup ? [...CODE_RULES, ...MARKUP_RULES] : CODE_RULES)
    for (const m of code.matchAll(pattern)) found.push({ rule, line: lineAt(code, m.index), text: m[0] });
  return found;
}

/** Em dashes outside comments: in code every one is in a string or in text of the page. */
function checkDashes(source: string, css: boolean): Finding[] {
  const comments = css ? /\/\*[\s\S]*?\*\//g : /\/\*[\s\S]*?\*\/|(^|[^:/\\"'`])\/\/.*$/gm;
  const code = blank(source, comments);
  return [...code.matchAll(/\u2014|\\u2014|&mdash;|\\2014/g)].map((m) => ({
    rule: "em-dash",
    line: lineAt(code, m.index),
    text: "em dash",
  }));
}

/**
 * The word in something a person could read. Left alone: the image scheme's and the change event's
 * names, names in code (`useVaultNames`, `sample-vault/`, `requests.vault`) and database statements.
 */
const VAULT = /(?<![-\w./])vaults?(?![-\w/]|\.\w)/i;
const NOT_SHOWN = /^(vault|vaults|vault-changed)$|^\s*(SELECT|INSERT|UPDATE|DELETE|CREATE|ALTER)\b/;
/** Rust is read token by token, so that a quote in a comment or a character opens no string. */
const RUST_TOKENS = /\/\/.*|\/\*[\s\S]*?\*\/|r(#*)"[\s\S]*?"\1|'(?:\\.|[^'\\\n])'|"(?:[^"\\]|\\[\s\S])*"/g;

/** The string literals and, in markup, the text between tags. */
function checkWord(source: string, rust: boolean): Finding[] {
  // Unit tests stand at the end of a Rust file.
  const shown = rust ? source.split(/^#\[cfg\(test\)\]\s*\n(?:pub(?:\([\w ]*\))? )?mod /m)[0] : source;
  const code = rust ? shown : blank(shown, /\/\*[\s\S]*?\*\/|(^|[^:/\\"'`])\/\/.*$/gm);
  const literals = rust
    ? RUST_TOKENS
    : /"(?:[^"\\\n]|\\.)*"|'(?:[^'\\\n]|\\.)*'|`(?:[^`\\]|\\[\s\S])*`|(?<=>)[^<>{}=;()]+(?=<|\{)/g;
  return [...code.matchAll(literals)].flatMap((m) => {
    if (rust && !/^r?#*"/.test(m[0])) return [];
    const text = m[0].replace(/^["'`]|["'`]$/g, "").replace(/\$\{[^}]*\}|\{[^}]*\}/g, "");
    return NOT_SHOWN.test(text) || !VAULT.test(text)
      ? []
      : [{ rule: "word", line: lineAt(code, m.index), text: m[0] }];
  });
}

function check(path: string, source: string): Finding[] {
  const css = path.endsWith(".css");
  const found = [
    ...(css ? checkCss(source) : checkCode(source, path.endsWith(".tsx"))),
    ...checkDashes(source, css),
    ...(css ? [] : checkWord(source, false)),
  ];
  const off = EXCEPTIONS.filter((e) => e.path.test(path));
  return found.filter((f) => !off.some((e) => e.rules === "all" || e.rules.includes(f.rule)));
}

const files = (readdirSync(SRC, { recursive: true }) as string[])
  .map((f) => relative(SRC, join(SRC, f)).replace(/\\/g, "/"))
  .filter((f) => /\.(css|tsx?)$/.test(f) && !f.endsWith(".d.ts"));
const read = (path: string) => readFileSync(join(SRC, path), "utf8").replace(/\r\n/g, "\n");

describe("presentation system", () => {
  it("reads the sources", () => {
    expect(files).toContain(TOKENS);
    expect(files).toContain("design/controls.css");
    expect(files).toContain("app/App.tsx");
  });

  it("style sheets and components keep to the tokens", () => {
    const findings = files.flatMap((path) =>
      check(path, read(path)).map((f) => `${path}:${f.line} [${f.rule}] ${f.text}`),
    );
    expect(findings).toEqual([]);
  });

  it("the errors and messages of the core do not call it a vault either", () => {
    const core = fileURLToPath(new URL("../../src-tauri/src/", import.meta.url));
    const findings = (readdirSync(core, { recursive: true }) as string[])
      .map((f) => f.replace(/\\/g, "/"))
      // Files of tests only; `crates/` beside `src/` holds the library copies.
      .filter((f) => f.endsWith(".rs") && !/(^|\/)tests\.rs$/.test(f))
      .flatMap((f) =>
        checkWord(readFileSync(join(core, f), "utf8").replace(/\r\n/g, "\n"), true).map(
          (found) => `${f}:${found.line} ${found.text}`,
        ),
      );
    expect(findings).toEqual([]);
  });

  it("every token that is used is defined", () => {
    const defined = new Set(
      files
        .filter((f) => f.endsWith(".css"))
        .flatMap((f) => [...read(f).matchAll(/(--[\w-]+)\s*:/g)].map((m) => m[1])),
    );
    // Set from code, per row.
    defined.add("--depth");
    defined.add("--md-input-lines"); // set per input from its maxLines
    defined.add("--card-color"); // set per card from the board's own colour
    const missing = files
      .filter((f) => f.endsWith(".css") && !f.startsWith("agent-kit/"))
      .flatMap((f) => [...read(f).matchAll(/var\((--[\w-]+)/g)].map((m) => `${f}: ${m[1]}`))
      .filter((use) => !defined.has(use.split(": ")[1]));
    expect(missing).toEqual([]);
  });

  it("has exactly the sizes and three weights of the design", () => {
    const tokens = read(TOKENS);
    const values = (prefix: string) =>
      [...tokens.matchAll(new RegExp(`--${prefix}-[\\w-]+:\\s*([^;]+);`, "g"))].map((m) => m[1]);
    expect([...new Set(values("fs"))].sort()).toEqual(
      ["12px", "13px", "14px", "15px", "16px", "17px", "19px", "21px", "23px", "26px"].sort(),
    );
    expect(values("fw")).toEqual(["400", "500", "600"]);
  });

  it("finds what is outside the system", () => {
    const rules = (path: string, source: string) => check(path, source).map((f) => f.rule);
    expect(rules("x.css", "a { font-size: 12.5px; }")).toEqual(["size"]);
    expect(rules("x.css", "a { font: 12px var(--mono) }")).toEqual(["size"]);
    expect(rules("x.css", "a { font-weight: 650; }")).toEqual(["weight"]);
    expect(rules("x.css", "a:hover { color: #fff; }")).toEqual(["colour"]);
    expect(rules("x.css", "a { border: 1px solid white }")).toEqual(["colour"]);
    expect(rules("x.css", "a { gap: 7px; padding: var(--sp-3) 5px; }")).toEqual(["distance", "distance"]);
    expect(rules("x.css", "a { margin-top: calc(-1 * var(--sp-2)); padding: 0 auto; }")).toEqual([]);
    expect(rules("x.css", "a { text-transform: uppercase; border-radius: 8px; }")).toEqual([
      "capitals",
      "radius",
    ]);
    expect(rules("x.tsx", 'const s = { color: "#d7e3dc" };')).toContain("colour");
    expect(rules("x.tsx", "<div style={{ paddingLeft: 8 + depth }} />")).toEqual(["distance"]);
    expect(rules("x.tsx", "<div style={{ width: 130 }} />")).toEqual(["distance"]);
    expect(rules("x.ts", "const card = { width: 250, height: 60 };")).toEqual([]);
    expect(rules("x.tsx", 'const h = { fontWeight: "680" };')).toContain("weight");
    expect(rules("x.tsx", "ctx.font = `11.5px sans-serif`;")).toContain("size");
    expect(rules("x.tsx", '<p title="a \u2014 b" />')).toEqual(["em-dash"]);
    expect(rules("x.tsx", '// a \u2014 comment\nconst url = "https://example.org/#add";')).toEqual([]);
    expect(rules("agent-kit/x.css", "a { color: #fff; }")).toEqual([]);
    expect(rules("x.tsx", "<p>Open the vault</p>")).toEqual(["word"]);
    expect(rules("x.ts", 'toast("Vault closed.");')).toEqual(["word"]);
    expect(rules("x.ts", 'convertFileSrc(p, "vault"); on("vault-changed"); import("./vaultNames");')).toEqual(
      [],
    );
  });
});
