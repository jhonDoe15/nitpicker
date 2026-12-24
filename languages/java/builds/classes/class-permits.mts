import path from 'node:path';
import { classSummaries, classSummary } from './class-summary.mts';
import { fieldOf, textOf, textsOf } from '../../../../shared/values/readers.mts';
import { OTHER_LANGUAGES_REPORT, sourceLines } from './other-languages.mts';
import { writeLines } from '../../../../shared/filesystem.mts';

type PermitsRun = { readonly classDirectories: unknown; readonly reportDir: string };

function permitsLines(summary: unknown): string[] {
  const name = textOf(fieldOf(summary, 'name')).replaceAll('/', '.');
  const usedMembers = fieldOf(summary, 'usedMembers');
  return textsOf(fieldOf(summary, 'permitted'))
    .filter((subclass) => !(usedMembers instanceof Set && usedMembers.has(subclass)))
    .map((subclass) => `${name} -> ${subclass.replaceAll('/', '.')}`);
}

export function permittedSubclasses(buffer: Buffer): string[] {
  return permitsLines(classSummary(buffer));
}

export function runPermits({ classDirectories, reportDir }: PermitsRun): void {
  const summaries = classSummaries(textsOf(classDirectories));
  const lines = summaries.flatMap((summary) => permitsLines(summary));
  writeLines(path.join(reportDir, 'permits.txt'), lines, textOf);
  writeLines(path.join(reportDir, OTHER_LANGUAGES_REPORT), sourceLines(summaries), textOf);
}
