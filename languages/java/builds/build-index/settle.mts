import { existsSync, readFileSync } from 'node:fs';
import path from 'node:path';
import { realPath } from '../../../../shared/paths/contained-path.mts';
import { fieldOf, listOf, parseJson, textOf } from '../../../../shared/values/readers.mts';
import type { JavaFinding } from '../../adapters/typed/java-values.mts';

type Line = { readonly source: string; readonly line: number };

function boundedIn(report: string): Line[] {
  if (!existsSync(report)) {
    return [];
  }
  return listOf(fieldOf(parseJson(readFileSync(report, 'utf8')), 'boundedThreadLocals')).map(
    (entry) => ({
      source: realPath(textOf(fieldOf(entry, 'source'))),
      line: Number(fieldOf(entry, 'line')),
    }),
  );
}

export function settledByIndex<Finding extends JavaFinding>(
  findings: readonly Finding[],
  { projectRoot, report }: { readonly projectRoot: string; readonly report: string },
): Finding[] {
  const bounded = boundedIn(report);
  return findings.filter((finding) => {
    const line = finding.location?.line;
    if (
      finding.tool !== 'errorprone' ||
      finding.rule !== 'ThreadLocalUsage' ||
      line === undefined
    ) {
      return true;
    }
    const file = realPath(path.resolve(projectRoot, finding.path));
    return !bounded.some((entry) => entry.source === file && entry.line === line);
  });
}
