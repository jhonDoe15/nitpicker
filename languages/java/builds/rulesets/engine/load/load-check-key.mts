import { createHash } from 'node:crypto';
import { existsSync, readFileSync } from 'node:fs';
import path from 'node:path';
import { childrenNamed, parseXml } from '../../../../../../shared/ingest/report-records.mts';

type KeyParts = { readonly javaHome: string; readonly pmdClasspath: readonly string[] };

const PATTERN = /<(?<kind>include-pattern|exclude-pattern)>(?<pattern>[^<&]*)<\/\k<kind>>/gu;
const ALWAYS_VALID = /^(?:\\Q[^\\]*\\E|\\[^A-Za-z0-9\s]|[\w /:@,~%=-])*(?:\.\*)?$/u;
const RULE_OF_FILE = /^(?<file>.+\.xml)(?:\/[^/]+)?$/u;

function digest(parts: readonly string[]): string {
  return createHash('sha256').update(JSON.stringify(parts)).digest('hex');
}

function withoutLiteralPaths(text: string): string {
  return text.replaceAll(PATTERN, (whole, kind: string, pattern: string) =>
    ALWAYS_VALID.test(pattern) ? `<${kind}/>` : whole,
  );
}

function referencedFiles(text: string): string[] {
  return childrenNamed(parseXml(text), 'rule').flatMap(({ attrs }) => {
    const file = RULE_OF_FILE.exec(attrs['ref'] ?? '')?.groups?.['file'];
    return file !== undefined && path.isAbsolute(file) && existsSync(file) ? [file] : [];
  });
}

function rulesetDigest(ruleset: string): string {
  const texts = new Map<string, string>();
  const files = new Set([ruleset]);
  for (const file of files) {
    const text = readFileSync(file, 'utf8');
    texts.set(file, withoutLiteralPaths(text));
    for (const reference of referencedFiles(text)) {
      files.add(reference);
    }
  }
  const names = [...files]
    .map((name, index) => ({ name, place: `<${String(index)}>` }))
    .toSorted((left, right) => right.name.length - left.name.length);
  return digest(
    [...texts.values()].map((text) =>
      names.reduce((kept, { name, place }) => kept.replaceAll(name, () => place), text),
    ),
  );
}

export function loadCheckKey(
  { javaHome, pmdClasspath }: KeyParts,
  rulesets: readonly string[],
): string {
  return `pmd-load-${digest([javaHome, ...pmdClasspath, '', ...rulesets.map((file) => rulesetDigest(file))])}`;
}
