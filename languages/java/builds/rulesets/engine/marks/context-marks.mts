import { existsSync, readFileSync, writeFileSync } from 'node:fs';
import path from 'node:path';
import type { EngineFinding } from '../../../../../../shared/engine/engine-rows.mts';
import { fieldOf, listOf, parseJson, textOf } from '../../../../../../shared/values/readers.mts';
import type { EngineRule } from '../pmd-rule-parts.mts';

export const CONTEXT_MARKS = 'context-marks.json';
const MARK_RULES = new URL('./context-marks.json', import.meta.url);

type MarkRule = { readonly name: string; readonly guards: string; readonly xpath: string };
type Mark = { readonly guards: string; readonly file: string; readonly line: number };

function markRules(): MarkRule[] {
  return listOf(parseJson(readFileSync(MARK_RULES, 'utf8'))).map((rule) => ({
    name: textOf(fieldOf(rule, 'name')),
    guards: textOf(fieldOf(rule, 'guards')),
    xpath: textOf(fieldOf(rule, 'xpath')),
  }));
}

/**
 * The engine rules that mark places the context facts clear for a rule of a tool that runs
 * outside the engine (forbidden-apis): each reports a line, and the tool's finding on that line
 * is dropped. PMD has no context facts, so only an engine run marks anything.
 */
export function contextMarkRules(): EngineRule[] {
  return markRules().map(({ name, xpath }) => ({
    name,
    xpath,
    port: '',
    message: name,
    suppress: '',
    properties: {},
    include: [],
    exclude: [],
    vouch: false,
  }));
}

/** The engine's rows without the marks, which are written to `context-marks.json` instead. */
export function withoutContextMarks(
  reportDir: string,
  rows: readonly EngineFinding[],
): EngineFinding[] {
  const guards = new Map(markRules().map(({ name, guards: rule }) => [name, rule] as const));
  const marks: Mark[] = rows.flatMap(({ rule, file, line }) => {
    const guarded = guards.get(rule);
    return guarded === undefined ? [] : [{ guards: guarded, file: path.resolve(file), line }];
  });
  writeFileSync(path.join(reportDir, CONTEXT_MARKS), JSON.stringify(marks));
  return rows.filter(({ rule }) => !guards.has(rule));
}

/** Whether the module's engine run marked the line of the absolute `file` as cleared for `rule`. */
function markKey(rule: string, file: string, line: unknown): string {
  return JSON.stringify([rule, file, String(line)]);
}

export function readContextMarks(
  reportDir: string,
): (rule: string, file: string, line: number | undefined) => boolean {
  const report = path.join(reportDir, CONTEXT_MARKS);
  if (!existsSync(report)) {
    return () => false;
  }
  const marked = new Set(
    listOf(parseJson(readFileSync(report, 'utf8'))).map((mark) =>
      markKey(
        textOf(fieldOf(mark, 'guards')),
        textOf(fieldOf(mark, 'file')),
        fieldOf(mark, 'line'),
      ),
    ),
  );
  return (rule, file, line) => line !== undefined && marked.has(markKey(rule, file, line));
}
