import { existsSync, readFileSync } from 'node:fs';
import path from 'node:path';
import { realPath } from '../../../../shared/paths/contained-path.mts';
import { fieldOf, listOf, parseJson, textOf } from '../../../../shared/values/readers.mts';
import type { JavaFinding } from '../../adapters/typed/java-values.mts';

type Line = { readonly source: string; readonly line: number };

const SETTLED = [
  { key: 'boundedThreadLocals', tool: 'errorprone', rule: 'ThreadLocalUsage' },
  { key: 'fixedPaths', tool: 'pmd', rule: 'PathFromParameter' },
];

function linesOf(report: string): (key: string) => Line[] {
  const facts = existsSync(report) ? parseJson(readFileSync(report, 'utf8')) : undefined;
  return (key) =>
    listOf(fieldOf(facts, key)).map((entry) => ({
      source: realPath(textOf(fieldOf(entry, 'source'))),
      line: Number(fieldOf(entry, 'line')),
    }));
}

export function settledByIndex<Finding extends JavaFinding>(
  findings: readonly Finding[],
  { projectRoot, report }: { readonly projectRoot: string; readonly report: string },
): Finding[] {
  const lines = linesOf(report);
  const settled = SETTLED.map((entry) => ({ ...entry, lines: lines(entry.key) }));
  return findings.filter((finding) => {
    const line = finding.location?.line;
    const known = settled.find(({ tool, rule }) => finding.tool === tool && finding.rule === rule);
    if (known === undefined || line === undefined) {
      return true;
    }
    const file = realPath(path.resolve(projectRoot, finding.path));
    return !known.lines.some((entry) => entry.source === file && entry.line === line);
  });
}
