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
  const files = childrenNamed(parseXml(text), 'rule').flatMap(({ attrs }) => {
    const file = RULE_OF_FILE.exec(attrs['ref'] ?? '')?.groups?.['file'];
    return file !== undefined && path.isAbsolute(file) && existsSync(file) ? [file] : [];
  });
  return [...new Set(files)].toSorted((left, right) => right.length - left.length);
}

function rulesetDigest(file: string, holders: readonly string[] = []): string {
  const text = readFileSync(file, 'utf8');
  const inside = [...holders, file];
  const references = referencedFiles(text)
    .filter((name) => !inside.includes(name))
    .map((name) => ({ name, digest: rulesetDigest(name, inside) }));
  return digest([
    references.reduce(
      (kept, reference) => kept.replaceAll(reference.name, reference.digest),
      withoutLiteralPaths(text),
    ),
    ...references.map((reference) => reference.digest),
  ]);
}

export function loadCheckKey(
  { javaHome, pmdClasspath }: KeyParts,
  rulesets: readonly string[],
): string {
  return `pmd-load-${digest([javaHome, ...pmdClasspath, '', ...rulesets.map((file) => rulesetDigest(file))])}`;
}
