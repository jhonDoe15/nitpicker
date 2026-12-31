import { readFileSync } from 'node:fs';
import path from 'node:path';
import { findingsOfRules } from '../../../test-support/rule-findings.mts';

type Marked = Readonly<Record<string, readonly string[]>>;

const MARK = /\/\/ reported (?<figure>\d+)$/u;
const FIGURE = / (?:has|nests control flow) (?<figure>\d+)/u;

export function casesOf(name: string): Map<string, string> {
  const text = readFileSync(path.join(import.meta.dirname, '../cases', `${name}.txt`), 'utf8');
  const sections = text.split(/^## /mu).slice(1);
  return new Map(
    sections.map((section) => {
      const end = section.indexOf('\n');
      return [section.slice(0, end), section.slice(end + 1)];
    }),
  );
}

export function filesOf(cases: ReadonlyMap<string, string>): Record<string, string> {
  return Object.fromEntries([...cases].map(([file, text]) => [`src/${file}`, text]));
}

export function markedLines(cases: ReadonlyMap<string, string>): Marked {
  return Object.fromEntries(
    [...cases].map(([file, text]) => [
      file,
      text.split('\n').flatMap((line, index) => {
        const figure = MARK.exec(line)?.groups?.['figure'];
        return figure === undefined ? [] : [`line ${String(index + 1)}: ${figure}`];
      }),
    ]),
  );
}

export function reportedLines(
  root: string,
  { rule, files }: { rule: string; files: Iterable<string> },
): Marked {
  const findings = findingsOfRules([rule], { projectRoot: root });
  const byPath = Map.groupBy(findings, (finding) => finding.path);
  return Object.fromEntries(
    [...files].map((file) => [
      file,
      (byPath.get(`src/${file}`) ?? [])
        .toSorted((left, right) => Number(left.location?.line) - Number(right.location?.line))
        .map(({ location, message }) => {
          const figure = FIGURE.exec(message)?.groups?.['figure'];
          return `line ${String(location?.line)}: ${String(figure)}`;
        }),
    ]),
  );
}
