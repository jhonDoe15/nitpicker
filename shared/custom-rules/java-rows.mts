import { readFileSync } from 'node:fs';
import { engineFindingOf, type EngineFinding } from '../engine/engine-rows.mts';
import { javaReport } from '../engine/report/engine-report.mts';
import { parsedJsonc } from '../jsonc/jsonc.mts';
import { fieldOf, listOf, textsOf } from '../values/readers.mts';

/** The row the custom rules give a Java file the grammar cannot read, as the TypeScript pass gives `!parse`. */
export const UNREAD_JAVA_RULE = '!parse';

/** The rows of an engine Java report: its findings, and a `!parse` row in place of those of an unread file. */
export function javaReportRows(out: string): EngineFinding[] {
  const parsed = parsedJsonc(readFileSync(out, 'utf8'));
  if (parsed.kind !== 'json') {
    throw new Error(`nitpicker-engine failed on the custom rules: unreadable Java report: ${parsed.reason}`);
  }
  const report = javaReport(parsed.value);
  const unread = textsOf(fieldOf(report, 'syntaxErrorFiles')).map((file) => ({
    file,
    rule: UNREAD_JAVA_RULE,
    line: 1,
    column: 1,
    message: 'the Java grammar cannot read the whole file',
  }));
  const findings = listOf(fieldOf(report, 'findings')).map(engineFindingOf);
  const unreadFiles = new Set(unread.map((row) => row.file));
  return [...findings.filter(({ file }) => !unreadFiles.has(file)), ...unread];
}
