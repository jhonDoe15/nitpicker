import { createHash } from 'node:crypto';
import { readFileSync } from 'node:fs';
import path from 'node:path';
import type { EngineFinding } from '../engine/engine-rows.mts';
import type { RuleHeader } from './rule-headers.mts';

export const CUSTOM_PREFIX = 'custom/';

/** A finding of a custom rule, or a note about a file the rules did not read. */
export type Finding = {
  readonly tool: string;
  readonly rule: string;
  readonly path: string;
  readonly identity: string;
  readonly message: string;
  readonly classification: string;
  readonly location?: {
    readonly line: number;
    readonly column?: number;
    readonly endLine?: number;
  };
  readonly labels?: string[];
};
const IDENTITY_HASH_LENGTH = 16;
const LINE_BREAKS = /\r\n|\r|\n/u;

/** The note for a file the custom rules did not read, or that one rule could not run on. */
export const FILE_NOT_READ_RULE = 'custom-rules/file-not-read';
const UNREAD_RULES = new Set(['!parse', '!types']);

function spannedText(lines: readonly string[], row: EngineFinding): string {
  const end = row.end ?? { line: row.line, column: (lines[row.line - 1] ?? '').length + 1 };
  if (end.line === row.line) {
    return (lines[row.line - 1] ?? '').slice(row.column - 1, end.column - 1);
  }
  const first = (lines[row.line - 1] ?? '').slice(row.column - 1);
  const middle = lines.slice(row.line, end.line - 1);
  const last = (lines[end.line - 1] ?? '').slice(0, end.column - 1);
  return [first, ...middle, last].join('\n');
}

/**
 * The code a row reports. A Java row counts only up to the end of its first line: the engine reports a declaration
 * at its keyword and ends it with its body, so a class keeps its identity when the lines inside change.
 */
function reportedText(lines: readonly string[], row: EngineFinding): string {
  if (!row.file.endsWith('.java')) {
    return spannedText(lines, row);
  }
  const end =
    row.end?.line === row.line ? row.end : { line: row.line, column: Number.POSITIVE_INFINITY };
  return spannedText(lines, {
    ...row,
    end: { line: row.line, column: Math.max(end.column, row.column) },
  });
}

function identityOf(lines: readonly string[], row: EngineFinding): string {
  const code = reportedText(lines, row).split(/\s+/u).filter(Boolean).join(' ');
  return `code:${createHash('sha256').update(code).digest('hex').slice(0, IDENTITY_HASH_LENGTH)}`;
}

function byPosition(left: EngineFinding, right: EngineFinding): number {
  return (
    left.file.localeCompare(right.file) || left.line - right.line || left.column - right.column
  );
}

type FileLines = (file: string) => readonly string[];

function fileLines(root: string): FileLines {
  const texts = new Map<string, readonly string[]>();
  return function linesOf(file: string): readonly string[] {
    const known = texts.get(file);
    if (known !== undefined) {
      return known;
    }
    const full = path.resolve(root, file);
    if (!full.startsWith(path.resolve(root) + path.sep)) {
      throw new Error(`the engine reported ${file}, which is outside the project ${root}`);
    }
    const lines = readFileSync(full, 'utf8').split(LINE_BREAKS);
    texts.set(file, lines);
    return lines;
  };
}

function occurrences(): (row: EngineFinding, identity: string) => string {
  const seen = new Map<string, number>();
  return function occurrence(row: EngineFinding, identity: string): string {
    const key = `${row.rule}\n${row.file}\n${identity}`;
    const count = seen.get(key) ?? 0;
    seen.set(key, count + 1);
    return count === 0 ? identity : `${identity}#${String(count)}`;
  };
}

function unreadNote(analyzerName: string, row: EngineFinding): Finding | undefined {
  const rule = row.rule.startsWith(`!${CUSTOM_PREFIX}`) ? row.rule.slice(1) : undefined;
  if (rule === undefined && !UNREAD_RULES.has(row.rule)) {
    return undefined;
  }
  const what =
    rule !== undefined
      ? `${rule} did not run on this file`
      : row.rule === '!types'
        ? 'The custom rules that ask for types did not run on this file, which needs the ' +
          "TypeScript 7 compiler and a tsconfig.json at the project's root that includes the file"
        : 'The custom rules did not run on this file';
  return {
    tool: analyzerName,
    rule: FILE_NOT_READ_RULE,
    path: row.file,
    identity: `${FILE_NOT_READ_RULE}:${rule ?? 'all'}`,
    message: `${what} (${row.message}); the other files were checked.`,
    classification: 'descriptive',
  };
}

function unreadNotes(analyzerName: string, rows: readonly EngineFinding[]): Finding[] {
  const notes = rows.flatMap((row) => unreadNote(analyzerName, row) ?? []);
  return [...new Map(notes.map((note) => [`${note.path}\n${note.identity}`, note])).values()];
}

/**
 * The engine's rows as findings of the analyzer: one per row of a known rule, `warning` rules report-only, and a
 * report-only note per file a rule could not read.
 */
export function customFindings(
  analyzerName: string,
  {
    root,
    rows,
    rules,
  }: { root: string; rows: readonly EngineFinding[]; rules: readonly RuleHeader[] },
): Finding[] {
  const byId = new Map(rules.map((rule) => [`${CUSTOM_PREFIX}${rule.id}`, rule]));
  const linesOf = fileLines(root);
  const occurrence = occurrences();
  const found = [...rows].sort(byPosition).flatMap((row) => {
    const rule = byId.get(row.rule);
    if (rule === undefined) {
      return [];
    }
    const finding: Finding = {
      tool: analyzerName,
      rule: row.rule,
      path: row.file,
      identity: occurrence(row, identityOf(linesOf(row.file), row)),
      message: row.message,
      classification: rule.severity === 'warning' ? 'descriptive' : 'enforceable',
      location: {
        line: row.line,
        column: row.column,
        ...(row.end === undefined ? {} : { endLine: row.end.line }),
      },
    };
    return rule.labels.length === 0 ? [finding] : [{ ...finding, labels: [...rule.labels] }];
  });
  return [...found, ...unreadNotes(analyzerName, rows)];
}
