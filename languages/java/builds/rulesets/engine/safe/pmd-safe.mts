import { existsSync, readFileSync, writeFileSync } from 'node:fs';
import path from 'node:path';
import { pmdMoments } from './pmd-moments.mts';

const FACT_CALL = /nitpicker:[A-Za-z]+\(\s*(?:'[^']*'\s*(?:,\s*'[^']*'\s*)*)?\)/gu;
const HAS_FACT_CALL = new RegExp(FACT_CALL.source, 'u');
const FILE_REFERENCE = /\bref="([^"]+?\.xml)((?:\/[^"]*)?)"/gu;

type Ruleset = {
  readonly file: string;
  readonly text: string;
  readonly targets: ReadonlyMap<string, string>;
};

function referencedFile(from: string, written: string): string | undefined {
  const file = path.isAbsolute(written) ? written : path.resolve(path.dirname(from), written);
  return existsSync(file) ? file : undefined;
}

function referencedTargets(file: string, text: string): Map<string, string> {
  return new Map(
    [...text.matchAll(FILE_REFERENCE)].flatMap(([, written = '']) => {
      const target = referencedFile(file, written);
      return target === undefined ? [] : [[written, target] as const];
    }),
  );
}

function readRulesets(roots: readonly string[]): Map<string, Ruleset> {
  const rulesets = new Map<string, Ruleset>();
  const queue = [...roots];
  for (const file of queue) {
    if (!rulesets.has(file)) {
      const text = readFileSync(file, 'utf8');
      const targets = referencedTargets(file, text);
      rulesets.set(file, { file, text, targets });
      queue.push(...targets.values());
    }
  }
  return rulesets;
}

function changedFiles(rulesets: ReadonlyMap<string, Ruleset>): Set<string> {
  const changed = new Set<string>();
  const queue = [...rulesets.values()]
    .filter(({ text }) => HAS_FACT_CALL.test(text))
    .map(({ file }) => file);
  for (const file of queue) {
    if (changed.has(file)) {
      continue;
    }
    changed.add(file);
    for (const referrer of referrersOf(rulesets, file)) {
      queue.push(referrer);
    }
  }
  return changed;
}

function referrersOf(rulesets: ReadonlyMap<string, Ruleset>, file: string): string[] {
  return [...rulesets.values()]
    .filter(({ targets }) => [...targets.values()].includes(file))
    .map((ruleset) => ruleset.file);
}

function copyName(file: string, count: number, reportDir: string): string {
  const prefix = count === 0 ? '' : `${String(count)}-`;
  return path.join(reportDir, `pmd-safe-${prefix}${path.basename(file)}`);
}

function freeCopyName(file: string, taken: ReadonlySet<string>, reportDir: string): string {
  const candidates = Array.from({ length: taken.size + 1 }, (_, count) =>
    copyName(file, count, reportDir),
  );
  const free = candidates.find((candidate) => !taken.has(candidate));
  if (free === undefined) {
    throw new Error(`no free copy name for ${file}`);
  }
  return free;
}

function copyNames(changed: ReadonlySet<string>, reportDir: string): Map<string, string> {
  const names = new Map<string, string>();
  for (const file of changed) {
    names.set(file, freeCopyName(file, new Set(names.values()), reportDir));
  }
  return names;
}

function writeCopy(
  { text, targets }: Ruleset,
  copy: string,
  names: ReadonlyMap<string, string>,
): void {
  const safe = text
    .replace(FACT_CALL, pmdMoments)
    .replace(FILE_REFERENCE, (whole, written: string, rule: string) => {
      const target = targets.get(written);
      return target === undefined ? whole : `ref="${names.get(target) ?? target}${rule}"`;
    });
  writeFileSync(copy, safe);
}

/**
 * The rulesets as PMD can read them. A rule that asks the engine's context facts (the `nitpicker:`
 * functions, which take only string literals) gets a copy in `reportDir` where each such call reads
 * as `pmdMoments` says; the copies of the rulesets it is referenced from point to that copy.
 */
export function pmdSafeRulesets(rulesets: readonly string[], reportDir: string): string[] {
  const roots = rulesets.filter((file) => existsSync(file)).map((file) => path.resolve(file));
  const all = readRulesets(roots);
  const names = copyNames(changedFiles(all), reportDir);
  for (const [file, copy] of names) {
    const ruleset = all.get(file);
    if (ruleset !== undefined) {
      writeCopy(ruleset, copy, names);
    }
  }
  return rulesets.map((file) =>
    existsSync(file) ? (names.get(path.resolve(file)) ?? path.resolve(file)) : file,
  );
}
