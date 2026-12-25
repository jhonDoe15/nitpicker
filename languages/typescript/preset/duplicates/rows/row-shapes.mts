import path from 'node:path';
import { readProjectFile } from '../../../../../shared/renamed-clones/files.mts';
import { normalizeTypescript } from '../../../../../shared/renamed-clones/normalize/typescript/typescript.mts';
import { RENAMED_SETTINGS } from '../../../../../shared/renamed-clones/tree.mts';
import { typescriptApi } from '../../../adapters/typed/typescript-program.mts';

type Side = { readonly file: string; readonly line: unknown };
type Clone = { readonly first: Side; readonly second: Side; readonly lines?: unknown };
type SourceLines = {
  readonly written: readonly string[];
  readonly normalized: readonly string[];
  readonly withoutRows: readonly string[];
};

const TOKEN = /[\p{L}\p{N}_$]+|""|[^\s\p{L}\p{N}_$]/gu;
const LINE_BREAK = /\r?\n/u;
const PUNCTUATION_ONLY = /^[\s()[\]{},;]*$/u;

function longestSharedRun(left: readonly string[], right: readonly string[]): number {
  let longest = 0;
  let runs: number[] = [];
  for (const line of left) {
    runs = right.map((other, at) => (line === other ? (runs[at - 1] ?? 0) + 1 : 0));
    longest = runs.reduce((most, run) => Math.max(most, run), longest);
  }
  return longest;
}

function codeLines(lines: readonly string[]): string[] {
  return lines.map((line) => line.trim()).filter((line) => !PUNCTUATION_ONLY.test(line));
}

function tokenCount(lines: readonly string[]): number {
  return lines.join('\n').match(TOKEN)?.length ?? 0;
}

function linesOf(projectRoot: string, file: string): SourceLines {
  const text = readProjectFile(projectRoot, file) ?? '';
  const [normalized = [], withoutRows = []] = [false, true].map((dropsRows) =>
    normalizeTypescript(text, path.basename(file), { ts: typescriptApi(), dropsRows }).split(
      LINE_BREAK,
    ),
  );
  return { written: text.split(LINE_BREAK), normalized, withoutRows };
}

function isMostlyRows({ normalized, withoutRows }: SourceLines): boolean {
  const left = tokenCount(withoutRows);
  return left < RENAMED_SETTINGS.minTokens && left * 2 < tokenCount(normalized);
}

export function sharesOnlyRowShape(projectRoot: string): (clone: Clone) => boolean {
  const known = new Map<string, SourceLines>();
  function partOf(side: Side, lines: number): SourceLines {
    const whole = known.get(side.file) ?? linesOf(projectRoot, side.file);
    known.set(side.file, whole);
    const from = Number(side.line) - 1;
    return {
      written: whole.written.slice(from, from + lines),
      normalized: whole.normalized.slice(from, from + lines),
      withoutRows: whole.withoutRows.slice(from, from + lines),
    };
  }
  return ({ first, second, lines }) => {
    const sides = [first, second].map((side) => partOf(side, Number(lines)));
    const [left = [], right = []] = sides.map(({ written }) => codeLines(written));
    return sides.every(isMostlyRows) && longestSharedRun(left, right) < RENAMED_SETTINGS.minLines;
  };
}
