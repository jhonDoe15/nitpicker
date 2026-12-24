import { existsSync, readFileSync, realpathSync } from 'node:fs';
import path from 'node:path';
import { fieldOf, listOf, parseJson, textOf } from '../../../../shared/values/readers.mts';
import type { JavaFinding } from '../../adapters/typed/java-values.mts';

type Lines = { readonly source: string; readonly first: number; readonly last: number };

function real(file: string): string {
  return existsSync(file) ? realpathSync.native(file) : file;
}

function boundedIn(report: string): Lines[] {
  if (!existsSync(report)) {
    return [];
  }
  return listOf(fieldOf(parseJson(readFileSync(report, 'utf8')), 'boundedThreadLocals')).map(
    (entry) => ({
      source: real(textOf(fieldOf(entry, 'source'))),
      first: Number(fieldOf(entry, 'first')),
      last: Number(fieldOf(entry, 'last')),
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
    const file = real(path.resolve(projectRoot, finding.path));
    return !bounded.some(
      ({ source, first, last }) => source === file && line >= first && line <= last,
    );
  });
}
