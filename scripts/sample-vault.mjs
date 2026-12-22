// Writes a fresh copy of the sample vault (scripts/sample-vault/) for runtime walks.
//
//   node scripts/sample-vault.mjs [folder]
//
// The default folder is tmp/sample-vault in the repository (ignored by Git). A folder written by
// this script is replaced on the next run; any other folder with content is left alone.
//
// A walk starts the dev build on the folder this prints, named in ENGRAM_LOCATION:
//
//   $env:ENGRAM_LOCATION = (node scripts/sample-vault.mjs); pnpm app:dev
//
// Debug builds only; the saved location is left as it is.
import { cpSync, existsSync, mkdirSync, readdirSync, rmSync, writeFileSync } from "node:fs";
import { join, resolve } from "node:path";
import { fileURLToPath } from "node:url";

const source = fileURLToPath(new URL("sample-vault/", import.meta.url));
const target = resolve(process.argv[2] ?? fileURLToPath(new URL("../tmp/sample-vault", import.meta.url)));
const marker = join(target, ".engram-sample");

if (existsSync(target) && readdirSync(target).length > 0) {
  if (!existsSync(marker)) {
    console.error(`${target} has other content; name an empty or new folder.`);
    process.exit(1);
  }
  rmSync(target, { recursive: true, force: true });
}
mkdirSync(target, { recursive: true });
writeFileSync(marker, "Written by scripts/sample-vault.mjs.\n");
cpSync(source, target, { recursive: true, filter: (path) => !path.endsWith(".gitattributes") });

// A note of 3,000 lines, to check that typing and scrolling stay quick.
const lines = ["# Long note", ""];
for (let section = 1; lines.length < 3000; section++) {
  lines.push(`## Section ${section}`, "");
  for (let i = 1; i <= 8; i++) {
    lines.push(`- Item ${i} with **bold**, a [[Spaced repetition|link]] and #learning/memory`);
  }
  lines.push("", `Text of section ${section} with math $x_{${section}}$ and \`code\`.`, "");
}
writeFileSync(join(target, "Long note.md"), lines.slice(0, 3000).join("\n") + "\n");

console.log(target);
