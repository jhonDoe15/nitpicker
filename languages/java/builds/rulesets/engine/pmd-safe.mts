import { existsSync, readFileSync, writeFileSync } from 'node:fs';
import path from 'node:path';

const FACT_CALL = /nitpicker:[A-Za-z]+\(\s*(?:'[^']*'\s*(?:,\s*'[^']*'\s*)*)?\)/gu;
const HAS_FACT_CALL = new RegExp(FACT_CALL.source, 'u');
const FILE_REFERENCE = /\bref="([^"]+?\.xml)((?:\/[^"]*)?)"/gu;

type Copies = Map<string, string>;

function referencedFile(from: string, written: string): string | undefined {
  const file = path.isAbsolute(written) ? written : path.resolve(path.dirname(from), written);
  return existsSync(file) ? file : undefined;
}

function referenceCopies(file: string, text: string, reportDir: string, copies: Copies) {
  return new Map(
    [...text.matchAll(FILE_REFERENCE)].flatMap(([, written = '']) => {
      const target = referencedFile(file, written);
      return target === undefined ? [] : [[written, safeCopy(target, reportDir, copies)] as const];
    }),
  );
}

function safeCopy(file: string, reportDir: string, copies: Copies): string {
  const known = copies.get(file);
  if (known !== undefined) {
    return known;
  }
  copies.set(file, file);
  const text = readFileSync(file, 'utf8');
  const targets = referenceCopies(file, text, reportDir, copies);
  const changed =
    HAS_FACT_CALL.test(text) ||
    [...targets].some(([written, copy]) => copy !== referencedFile(file, written));
  if (!changed) {
    return file;
  }
  const safe = text
    .replace(FACT_CALL, 'false()')
    .replace(FILE_REFERENCE, (whole, written: string, rule: string) => {
      const copy = targets.get(written);
      return copy === undefined ? whole : `ref="${copy}${rule}"`;
    });
  const written = new Set(copies.values());
  const name = (count: number) =>
    path.join(
      reportDir,
      `pmd-safe-${count === 0 ? '' : `${String(count)}-`}${path.basename(file)}`,
    );
  let count = 0;
  while (written.has(name(count))) {
    count += 1;
  }
  const copy = name(count);
  writeFileSync(copy, safe);
  copies.set(file, copy);
  return copy;
}

/**
 * The rulesets as PMD can read them. A rule that asks the engine's context facts (the `nitpicker:`
 * functions, which take only string literals and are written where `false` keeps the rule reporting)
 * gets a copy in `reportDir` where every such call reads `false()`, so PMD reports as if no fact were
 * known; the copies of the rulesets it is referenced from point to that copy.
 */
export function pmdSafeRulesets(rulesets: readonly string[], reportDir: string): string[] {
  const copies: Copies = new Map();
  return rulesets.map((file) =>
    existsSync(file) ? safeCopy(path.resolve(file), reportDir, copies) : file,
  );
}
