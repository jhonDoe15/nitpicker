import { closeSync, createReadStream, openSync, readFileSync, readSync } from 'node:fs';
import { createInterface } from 'node:readline';
import { StringDecoder } from 'node:string_decoder';
import { textOf } from '../values/readers.mts';
import { lintRows } from './report/engine-report.mts';

const CHUNK_BYTES = 1024 * 1024;

function parsed(text: string): unknown {
  const value: unknown = JSON.parse(text);
  return value;
}

export type EngineFinding = {
  readonly file: string;
  readonly rule: string;
  readonly line: number;
  readonly column: number;
  readonly message: string;
  readonly end?: { readonly line: number; readonly column: number };
  readonly conditions?: readonly (readonly [string, string])[];
  /** The fix and suggestion cells as the engine wrote them, for the replay to hand to ESLint. */
  readonly offered?: readonly [unknown, unknown];
};

/** The row an engine writes, per file, for a rule it declines to answer; the rule's name is the message. */
export const HAND_BACK_RULE = '_HandBack';
const PARSE_FAILURE_RULE = '!parse';
const NO_TYPES_RULE = '!types';
export const OUTSIDE_PROJECT = 'the file is not in the TypeScript project';

function endOf(line: unknown, column: unknown): Pick<EngineFinding, 'end'> {
  return typeof line === 'number' && typeof column === 'number' ? { end: { line, column } } : {};
}

function cellsOf(row: unknown): readonly unknown[] {
  return Array.isArray(row) ? row : [];
}

function conditionsOf(cell: unknown): Pick<EngineFinding, 'conditions'> {
  const conditions = cellsOf(cell).map((pair) => cellsOf(pair).map(String));
  return conditions.length === 0
    ? {}
    : { conditions: conditions.map(([kind = '', value = '']) => [kind, value] as const) };
}

function offeredOf(fix: unknown, suggest: unknown): Pick<EngineFinding, 'offered'> {
  return (fix ?? undefined) === undefined && (suggest ?? undefined) === undefined
    ? {}
    : { offered: [fix, suggest] };
}

function findingOf(row: unknown): EngineFinding {
  const [file, rule, line, column, message, endLine, endColumn, conditions, fix, suggest] =
    cellsOf(row);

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
  const rows = lintRows(report);
  if (!Array.isArray(rows)) {
    throw new TypeError('nitpicker-engine did not write a list of findings');
  }
  return rows.map(findingOf);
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

export function isOutsideProject({ rule, message }: EngineFinding): boolean {
  return rule === NO_TYPES_RULE && message === OUTSIDE_PROJECT;
}

function fallbackLine(finding: EngineFinding, outsideAnswered: (file: string) => boolean): string {
  const { file, rule, message } = finding;
  return isOutsideProject(finding) && outsideAnswered(file)
    ? `nitpicker: ${file} is not in the TypeScript project, so no rule that needs types runs on it\n`
    : `nitpicker: ${file} falls back to ESLint (${rule}): ${message}\n`;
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

export async function* readEngineLines(file: string): AsyncGenerator<unknown, void> {
  const lines = createInterface({ input: createReadStream(file, 'utf8'), crlfDelay: Infinity });
  for await (const line of lines) {
    if (line !== '') {
      yield parsed(line);
    }
  }
}

export function byteChunks(descriptor: number): Iterable<Buffer> {
  const buffer = Buffer.alloc(CHUNK_BYTES);
  const reached = { position: 0 };
  return {
    [Symbol.iterator]: () => ({
      next: (): IteratorResult<Buffer> => {
        const read = readSync(descriptor, buffer, 0, buffer.length, reached.position);
        reached.position += read;
        return read > 0
          ? { done: false, value: buffer.subarray(0, read) }
          : { done: true, value: undefined };
      },
    }),
  };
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
