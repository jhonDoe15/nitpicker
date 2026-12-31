const GUIDE_LINK = /^[ \t]*guide: ['"](?:docs|spec)\/[\w./-]+\.md['"],?$/gmu;
const GUIDE_READER = /from '[\w./-]*\/reference\/build\/guide-pages\.mts'/u;
const GUIDE_PAGE = /^(?:docs|spec)\/.*\.md$/u;
const STRING_LITERAL = /'([^'\\\n]*)'|"([^"\\\n]*)"|`([^`\\$\n]*)`/gu;
const ARGUMENT_GAP = /^\s*,\s*$/u;
const PLAUSIBLE_PATH = /^[\w@.\-/]+$/u;
const MAX_JOINED_PARTS = 6;
const MAX_PATH_LENGTH = 200;

function literalRuns(text: string): string[][] {
  const runs: string[][] = [];
  let previousEnd = -1;
  for (const match of text.matchAll(STRING_LITERAL)) {
    const value = match.slice(1).join('');
    const adjacent = previousEnd >= 0 && ARGUMENT_GAP.test(text.slice(previousEnd, match.index));
    const last = runs.at(-1);
    if (adjacent && last !== undefined) {
      last.push(value);
    } else {
      runs.push([value]);
    }
    previousEnd = match.index + match[0].length;
  }
  return runs;
}

function plausibleJoins(run: readonly string[]): string[] {
  return run
    .flatMap((_part, start) =>
      run
        .slice(start, start + MAX_JOINED_PARTS)
        .map((_next, length) => run.slice(start, start + length + 1).join('/')),
    )
    .filter((joined) => PLAUSIBLE_PATH.test(joined) && joined.length <= MAX_PATH_LENGTH);
}

/**
 * String literals that can name a path, and the joins of adjacent literal arguments:
 * `path.join(dir, 'fixtures', 'a.json')` yields `fixtures`, `a.json` and `fixtures/a.json`.
 */
export function pathLiterals(file: string, text: string): string[] {
  const source = file === 'shared/reference/pages.mts' ? text.replace(GUIDE_LINK, '') : text;
  return [...new Set(literalRuns(source).flatMap(plausibleJoins))];
}

export function guidePagesRead(file: string, text: string, files: readonly string[]): string[] {
  return file.endsWith('.test.mts') && GUIDE_READER.test(text)
    ? files.filter((candidate) => GUIDE_PAGE.test(candidate))
    : [];
}
