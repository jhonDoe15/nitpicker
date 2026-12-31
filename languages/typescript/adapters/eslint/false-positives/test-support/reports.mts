import path from 'node:path';
import { fieldOf } from '../../../../../../shared/values/readers.mts';
import { typescriptApi } from '../../../typed/typescript-program.mts';
import { scriptKind } from '../../syntax.mts';
import { withoutKnownFalsePositives } from '../report-filters.mts';

const ts = typescriptApi();

export type Reported = {
  readonly needle: string;
  readonly occurrence?: number;
  readonly text?: string;
};

function lineAndColumn(source: string, offset: number): { line: number; column: number } {
  const before = source.slice(0, offset).split('\n');
  return { line: before.length, column: (before.at(-1) ?? '').length + 1 };
}

export type ReportedMessage = {
  readonly ruleId: string;
  readonly message: string;
  readonly line: number;
  readonly column: number;
  readonly endLine: number;
  readonly endColumn: number;
};

export function messageAt(source: string, ruleId: string, reported: Reported): ReportedMessage {
  const offset = Array.from({ length: (reported.occurrence ?? 0) + 1 }).reduce<number>(
    (previous) => source.indexOf(reported.needle, previous + 1),
    -1,
  );
  if (offset === -1) {
    throw new Error(`${reported.needle} is not in the source`);
  }
  const start = lineAndColumn(source, offset);
  const end = lineAndColumn(source, offset + reported.needle.length);
  return {
    ruleId,
    message: reported.text ?? 'reported',
    line: start.line,
    column: start.column,
    endLine: end.line,
    endColumn: end.column,
  };
}

export function reviewed(
  file: string,
  source: string,
  ruleId: string,
  reports: readonly Reported[],
  root = process.cwd(),
): unknown[] {
  const sourceFile = ts.createSourceFile(
    file,
    source,
    ts.ScriptTarget.Latest,
    true,
    scriptKind(file),
  );
  const messages = reports.map((reported) => messageAt(source, ruleId, reported));
  return withoutKnownFalsePositives(messages, sourceFile, {
    relativePath: file,
    canonicalPath: path.resolve(root, file),
  });
}

function positionKey(message: unknown): string {
  return JSON.stringify([fieldOf(message, 'line'), fieldOf(message, 'column')]);
}

export function keptNeedles(
  file: string,
  source: string,
  ruleId: string,
  reports: readonly Reported[],
  root = process.cwd(),
): string[] {
  const kept = new Set(reviewed(file, source, ruleId, reports, root).map(positionKey));
  return reports
    .filter((reported) => kept.has(positionKey(messageAt(source, ruleId, reported))))
    .map(({ needle }) => needle);
}
