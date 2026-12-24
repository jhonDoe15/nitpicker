import { existsSync, readFileSync } from 'node:fs';
import path from 'node:path';
import { realPath } from '../../../../shared/paths/contained-path.mts';
import { fieldOf, listOf, parseJson, textOf } from '../../../../shared/values/readers.mts';
import type { JavaFinding } from '../../adapters/typed/java-values.mts';

type Line = { readonly source: string; readonly line: number };

const SETTLED = [
  { tool: 'errorprone', rule: 'ThreadLocalUsage', field: 'boundedThreadLocals' },
  { tool: 'pmd', rule: 'TestClassWithoutTestCases', field: 'sharedTestBases' },
  { tool: 'pmd', rule: 'PathFromParameter', field: 'fixedPaths' },
];

function linesIn(answers: unknown, field: string): Line[] {
  return listOf(fieldOf(answers, field)).map((entry) => ({
    source: realPath(textOf(fieldOf(entry, 'source'))),
    line: Number(fieldOf(entry, 'line')),
  }));
}

export function settledByIndex<Finding extends JavaFinding>(
  findings: readonly Finding[],
  { projectRoot, report }: { readonly projectRoot: string; readonly report: string },
): Finding[] {
  if (!existsSync(report)) {
    return [...findings];
  }
  const answers = parseJson(readFileSync(report, 'utf8'));
  const settled = SETTLED.map((entry) => ({ ...entry, lines: linesIn(answers, entry.field) }));
  return findings.filter((finding) => {
    const answer = settled.find(({ tool, rule }) => finding.tool === tool && finding.rule === rule);
    if (answer === undefined || answer.lines.length === 0) {
      return true;
    }
    const file = realPath(path.resolve(projectRoot, finding.path));
    return !answer.lines.some(
      ({ source, line }) => source === file && line === finding.location?.line,
    );
  });
}
