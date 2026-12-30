import { readProjectFile } from '../../../../../shared/renamed-clones/files.mts';
import { RENAMED_SETTINGS, withScratchTree } from '../../../../../shared/renamed-clones/tree.mts';
import type { Environment } from '../../../../../shared/engine/engine-files.mts';
import {
  trackTemporaryPath,
  untrackTemporaryPath,
} from '../../../../../core/tooling/temporary-files.mts';
import { writeBlanked } from '../blanked.mts';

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

type Project = { readonly projectRoot: string; readonly environment: Environment };

function blankedLines(
  files: readonly string[],
  { projectRoot, environment }: Project,
  dropsRows: boolean,
): ReadonlyMap<string, readonly string[]> {
  return withScratchTree(
    { track: trackTemporaryPath, untrack: untrackTemporaryPath },
    ({ tree }) => {
      writeBlanked(files, { projectRoot, tree, dropsRows, environment });
      return new Map(
        files.map((file) => [file, (readProjectFile(tree, file) ?? '').split(LINE_BREAK)]),
      );
    },
  );
}

function linesOf(files: readonly string[], project: Project): ReadonlyMap<string, SourceLines> {
  const normalized = blankedLines(files, project, false);
  const withoutRows = blankedLines(files, project, true);
  return new Map(
    files.map((file) => [
      file,
      {
        written: (readProjectFile(project.projectRoot, file) ?? '').split(LINE_BREAK),
        normalized: normalized.get(file) ?? [],
        withoutRows: withoutRows.get(file) ?? [],
      },
    ]),
  );
}

function isMostlyRows({ normalized, withoutRows }: SourceLines): boolean {
  const left = tokenCount(withoutRows);
  return left < RENAMED_SETTINGS.minTokens && left * 2 < tokenCount(normalized);
}

function part(source: SourceLines | undefined, side: Side, lines: number): SourceLines {
  const from = Number(side.line) - 1;
  function cut(all: readonly string[] = []): readonly string[] {
    return all.slice(from, from + lines);
  }
  return {
    written: cut(source?.written),
    normalized: cut(source?.normalized),
    withoutRows: cut(source?.withoutRows),
  };
}

export function withoutRowShapes<Found extends Clone>(
  clones: readonly Found[],
  project: Project,
): Found[] {
  if (clones.length === 0) {
    return [];
  }
  const files = [...new Set(clones.flatMap(({ first, second }) => [first.file, second.file]))];
  const sources = linesOf(files, project);
  return clones.filter(({ first, second, lines }) => {
    const sides = [first, second].map((side) => part(sources.get(side.file), side, Number(lines)));
    const [left = [], right = []] = sides.map(({ written }) => codeLines(written));
    return !(
      sides.every(isMostlyRows) && longestSharedRun(left, right) < RENAMED_SETTINGS.minLines
    );
  });
}
