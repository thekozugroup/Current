/**
 * Compares the sentences that the tests' fakes say with the engine's source, as the app's own tests cannot read files:
 *
 *   node tests/compare-sentences.mjs
 *
 * It lists every sentence in an `engine-sentences.ts` that is in no text of `crates/current-core/src`, and fails when
 * there is one. A value counts as a gap on both sides: `{}` in Rust, `{}` or `${…}` in TypeScript. A text the engine
 * holds by name, `{USE_KEY_FIELD}` for `const USE_KEY_FIELD: &str = "…"`, is read as that text and is no gap.
 * The engine's tests are not read: test files, and what follows `#[cfg(test)] mod … {` in a file.
 */
import { globSync, readFileSync } from "node:fs";
import { dirname, join, relative } from "node:path";
import { fileURLToPath } from "node:url";

const root = join(dirname(fileURLToPath(import.meta.url)), "..");
const files = (pattern) => globSync(pattern, { cwd: root }).map((file) => join(root, file));
const GAP = "\u0000";

/** A Rust text as written, with a line that ends in `\` joined to the next. */
const plain = (text) =>
  text
    .replace(/\\\r?\n\s*/g, "")
    .replace(/\\n/g, "\n")
    .replace(/\\(.)/g, "$1");

/** The texts a Rust file gives a name: `const NAME: &str = "…"`. */
const namedTexts = (source) =>
  [...source.matchAll(/\bconst ([A-Z][A-Z0-9_]*): &(?:'static )?str\s*=\s*"((?:[^"\\]|\\[\s\S])*)"/g)].map(
    ([, name, text]) => [name, plain(text)],
  );

/** The texts of a Rust file. A name in braces stands for its text when `named` has it, and is a gap otherwise. */
const rustTexts = (source, named) =>
  [...source.matchAll(/"((?:[^"\\]|\\[\s\S])*)"/g)].map(([, text]) =>
    plain(text)
      .replace(/\{([A-Z][A-Z0-9_]*)\}/g, (whole, name) => named.get(name) ?? whole)
      .replace(/\{[^{}]*\}/g, GAP),
  );

/** The sentences of a TypeScript file: its texts with a space in them, outside comments and imports. */
function sentences(source) {
  const code = source.replace(/\/\*[\s\S]*?\*\/|^\s*\/\/.*$|^import .*$/gm, "");
  return [...code.matchAll(/"((?:[^"\\\n]|\\.)*)"|`((?:[^`\\]|\\.)*)`/g)]
    .map(([, plain, template]) => plain ?? template)
    .map((text) => text.replace(/\$\{(?:[^{}`]|`[^`]*`)*\}/g, GAP).replace(/\{[^{}]*\}/g, GAP))
    .filter((text) => /\w \w/.test(text));
}

/** A Rust file without its tests: it ends where its test module begins. A sentence only a test holds is in no engine. */
const withoutTests = (source) => source.replace(/^#\[cfg\(test\)\]\s*(?:pub(?:\([a-z]+\))? )?mod \w+\s*\{[\s\S]*$/m, "");
const isTest = (file) => /(?:^|[\\/])tests?(?:[\\/]|\.rs$)/.test(relative(root, file));
const sources = files("crates/current-core/src/**/*.rs")
  .filter((file) => !isTest(file))
  .map((file) => withoutTests(readFileSync(file, "utf8")));
/** Each name with its text. A name that two files give different texts stands for neither. */
const named = new Map();
const twice = new Set();
for (const [name, text] of sources.flatMap(namedTexts)) {
  if (named.has(name) && named.get(name) !== text) twice.add(name);
  named.set(name, text);
}
for (const name of twice) named.delete(name);
const engine = sources.flatMap((source) => rustTexts(source, named));
const shapeOf = (text) =>
  text
    .split(GAP)
    .map((piece) => piece.replace(/[.*+?^${}()|[\]\\]/g, "\\$&"))
    .join("[\\s\\S]{0,80}?");
/** The engine's sentences with gaps that say enough by themselves to know a filled one by. */
const templates = engine
  .filter((one) => one.includes(GAP) && /\w \w+ \w/.test(one))
  .map((one) => ({ shape: new RegExp(`^${shapeOf(one)}$`), fixed: one.replaceAll(GAP, "").length }));
/** Whether the engine has a text, whole, as a part of one, or as one of its own with the gaps filled. */
function inEngine(text) {
  const shape = new RegExp(shapeOf(text));
  return (
    engine.some((one) => shape.test(one)) ||
    templates.some((one) => one.fixed * 2 > text.length && one.shape.test(text))
  );
}

let compared = 0;
let lost = 0;
for (const file of files("tests/**/engine-sentences.ts")) {
  for (const sentence of sentences(readFileSync(file, "utf8"))) {
    compared++;
    if (inEngine(sentence)) continue;
    lost++;
    console.error(`${relative(root, file)}: not in the engine: ${sentence.replaceAll(GAP, "{}")}`);
  }
}
console.log(`${compared} sentences compared, ${lost} not in the engine.`);
process.exitCode = lost > 0 ? 1 : 0;
