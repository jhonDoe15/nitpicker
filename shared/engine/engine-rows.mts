import { closeSync, openSync, readFileSync } from 'node:fs';
import { StringDecoder } from 'node:string_decoder';
import { listOf, textOf } from '../values/readers.mts';
import { byteChunks } from '../file-chunks/byte-chunks.mts';
import { lintRows } from './report/engine-report.mts';

function parsed(text: string): unknown {
  const value: unknown = JSON.parse(text);
  return value;
}

type Place = { readonly line: number; readonly column: number };
type Range = Place & { readonly end: Place };

export type EngineFinding = {
  readonly file: string;
  readonly rule: string;
  readonly line: number;
  readonly column: number;
  readonly message: string;
  readonly end?: Place;
  readonly conditions?: readonly (readonly [string, string])[];
  /** The fix and suggestion cells as the engine wrote them, for the replay to hand to ESLint. */
  readonly offered?: readonly [unknown, unknown];
  /** Where a disable directive has to reach, when that is not the reported range. */
  readonly silencedOver?: Range;
};

/** The row an engine writes, per file, for a rule it declines to answer; the rule's name is the message. */
export const HAND_BACK_RULE = '_HandBack';
const PARSE_FAILURE_RULE = '!parse';
const NO_TYPES_RULE = '!types';
export const OUTSIDE_PROJECT = 'the file is not in the TypeScript project';

function endOf(line: unknown, column: unknown): Pick<EngineFinding, 'end'> {
  return typeof line === 'number' && typeof column === 'number' ? { end: { line, column } } : {};
}

function conditionsOf(cell: unknown): Pick<EngineFinding, 'conditions'> {
  const conditions = listOf(cell).map((pair) => listOf(pair).map(String));
  return conditions.length === 0
    ? {}
    : { conditions: conditions.map(([kind = '', value = '']) => [kind, value] as const) };
}

function offeredOf(fix: unknown, suggest: unknown): Pick<EngineFinding, 'offered'> {
  return (fix ?? undefined) === undefined && (suggest ?? undefined) === undefined
    ? {}
    : { offered: [fix, suggest] };
}

function silencedOverOf(cell: unknown): Pick<EngineFinding, 'silencedOver'> {
  const [start, end] = listOf(cell).map((place) => listOf(place).map(Number));
  if (start === undefined || end === undefined) {
    return {};
  }
  const [line = 0, column = 0] = start;
  const [endLine = 0, endColumn = 0] = end;
  return { silencedOver: { line, column, end: { line: endLine, column: endColumn } } };
}

function findingOf(row: unknown): EngineFinding {
  const [file, rule, line, column, message, ...details] = listOf(row);
  const [endLine, endColumn, conditions, fix, suggest, silencedOver] = details;

  if (
    typeof file !== 'string' ||
    typeof rule !== 'string' ||
    typeof line !== 'number' ||
    typeof column !== 'number' ||
    typeof message !== 'string'
  ) {
    throw new TypeError(
      `nitpicker-engine wrote a row that is not a finding: ${JSON.stringify(row)}`,
    );
  }
  return {
    file,
    rule,
    line,
    column,
    message,
    ...endOf(endLine, endColumn),
    ...conditionsOf(conditions),
    ...offeredOf(fix, suggest),
    ...silencedOverOf(silencedOver),
  };
}

export function engineFindingOf(finding: unknown): EngineFinding {
  const fields = new Map<string, unknown>(
    typeof finding === 'object' && finding !== null ? Object.entries(finding) : [],
  );
  return {
    file: String(fields.get('file')),
    rule: String(fields.get('rule')),
    line: Number(fields.get('line')),
    column: Number(fields.get('column')),
    message: String(fields.get('message')),
    ...endOf(fields.get('endLine'), fields.get('endColumn')),
  };
}

export function engineFindings(report: unknown): EngineFinding[] {
  return lintRows(report).map(findingOf);
}

export function readEngineFindings(file: string): EngineFinding[] {
  return engineFindings(parsed(readFileSync(file, 'utf8')));
}

export type Trace = (line: string) => void;

export function engineTrace(
  environment: Readonly<Record<string, string | undefined>>,
  write: Trace,
): Trace | undefined {
  return environment['NITPICKER_ENGINE_TRACE'] ? write : undefined;
}

/** The engine flag that has it trace its passes, when the environment asks nitpicker to trace the engine. */
export function traceArguments(
  environment: Readonly<Record<string, string | undefined>>,
): string[] {
  return environment['NITPICKER_ENGINE_TRACE'] ? ['--debug', 'trace'] : [];
}

export function traceLines(trace: Trace | undefined, lines: readonly string[]): void {
  if (trace === undefined) {
    return;
  }
  for (const line of lines) {
    trace(line);
  }
}

export function isParseFailure({ rule }: EngineFinding): boolean {
  return rule === PARSE_FAILURE_RULE;
}

export function isWithoutTypes({ rule }: EngineFinding): boolean {
  return rule === NO_TYPES_RULE;
}

export function isOutsideProject({ rule, message }: EngineFinding): boolean {
  return rule === NO_TYPES_RULE && message === OUTSIDE_PROJECT;
}

function fallbackLine(finding: EngineFinding, outsideAnswered: (file: string) => boolean): string {
  const { file, rule, message } = finding;
  return isOutsideProject(finding) && outsideAnswered(file)
    ? `nitpicker: ${file} is not in the TypeScript project, so no rule that cannot answer without types runs on it\n`
    : `nitpicker: the engine has no answer for ${file} (${rule}): ${message}\n`;
}

export function fallbackLines(
  findings: readonly EngineFinding[],
  outsideAnswered: (file: string) => boolean = () => false,
): string[] {
  return findings
    .filter(({ rule }) => rule === PARSE_FAILURE_RULE || rule === NO_TYPES_RULE)
    .map((finding) => fallbackLine(finding, outsideAnswered));
}

function filesWithout(
  files: readonly string[],
  findings: readonly EngineFinding[],
  markers: readonly string[],
): string[] {
  const marked = new Set<string>();
  for (const { rule, file } of findings) {
    if (markers.includes(rule)) {
      marked.add(file);
    }
  }
  return files.filter((file) => !marked.has(file));
}

export function parsedFiles(
  files: readonly string[],
  findings: readonly EngineFinding[],
): string[] {
  return filesWithout(files, findings, [PARSE_FAILURE_RULE]);
}

export function typedFiles(
  files: readonly string[],
  findings: readonly EngineFinding[],
  outsideAnswered: (file: string) => boolean,
): string[] {
  const handedBack = findings.filter(
    (finding) => !(isOutsideProject(finding) && outsideAnswered(finding.file)),
  );
  return filesWithout(files, handedBack, [PARSE_FAILURE_RULE, NO_TYPES_RULE]);
}

function* textChunks(descriptor: number): Generator<string, void> {
  const decoder = new StringDecoder('utf8');
  for (const chunk of byteChunks(descriptor)) {
    yield decoder.write(chunk);
  }
  yield decoder.end();
}

export function* readEngineLinesSync<Line>(
  file: string,
  parse: (text: string) => Line,
): Generator<Line, void> {
  const descriptor = openSync(file, 'r');
  try {
    let pending: string[] = [];
    for (const chunk of textChunks(descriptor)) {
      const parts = chunk.split('\n');
      const last = textOf(parts.pop());
      if (parts.length > 0) {
        parts[0] = [...pending, parts[0]].join('');
        pending = [];
      }
      pending.push(last);
      yield* parts.filter((line) => line !== '').map((line) => parse(line));
    }
    const rest = pending.join('');
    if (rest !== '') {
      yield parse(rest);
    }
  } finally {
    closeSync(descriptor);
  }
}
