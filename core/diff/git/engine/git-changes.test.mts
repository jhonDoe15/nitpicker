import { execFileSync } from 'node:child_process';
import { readFileSync, rmSync, writeFileSync } from 'node:fs';
import path from 'node:path';
import { describe, expect, it } from 'vitest';
import { engineEnvironment } from '../../../../shared/engine/engine-environment.config.mts';
import { findEngine } from '../../../../shared/engine/engine-binary.mts';
import { formatAgnosticText } from '../../../../shared/source-text/format-tokens.mts';
import { readChangedLines } from '../patches/changed-lines.mts';
import { readRepositoryChanges } from '../patches/changes.mts';
import { captureWorkingTree, resolveComparison } from '../repository/git.mts';
import { writeFiles } from '../test-support/fixture-files.mts';
import { commit, fixtureGit, useGitFixtures } from '../test-support/git-repository.mts';

const { createGitRepository, temporaryRoot } = useGitFixtures();
const engine = findEngine(engineEnvironment());

const BASE = {
  'app/src/total.ts': [
    'export function total(prices: number[], tax = 1_000.50) {',
    '  let sum = 0;',
    "  for (const price of prices) sum += price; // add 'each'",
    '  return /[/]a/g.test(`${sum}`) ? sum : sum * tax;',
    '}',
    'export const label = (name) => ({ name, },);',
    '',
  ].join('\n'),
  'app/src/Total.java': [
    'class Total {',
    '  int sum(int[] values) {',
    '    int sum = 0;',
    '    return sum;',
    '  }',
    '  String text = """',
    '      a "quoted" line',
    '      """;',
    '}',
    '',
  ].join('\n'),
  'app/total.py': [
    'def total(prices, tax=1):',
    '    """Adds up."""',
    '    if prices: return sum(prices)',
    "    name = f'{tax!r}' \\",
    "        + rb'raw'",
    '    return lambda x: x',
    '',
  ].join('\n'),
  'app/total.go':
    'package total\n\nfunc Sum(a, b int) int {\n\tif (a > b) {\n\t\treturn a\n\t}\n\treturn b\n}\n',
  'app/Total.kt':
    'fun total(values: List<Int>): Int {\n  val sum = values.sum() /* /* nested */ */\n  return sum\n}\n',
  'app/notes.txt': 'one\ntwo\n',
  'app/old/place.ts': 'export const place = 1;\nexport const other = 2;\n',
  'outside.ts': 'export const outside = 1;\n',
  'app/moved.py':
    'class A:\n    def one(self):\n        first = 1\n        second = 2\n        return first\n',
  'app/loop.go': 'package total\n\nfunc Loop() {\n\tfor (i := 0; i < 1; i++) {\n\t}\n}\n',
  'app/view.tsx': 'export const view = () => (\n  <div title="a">{1 / 2}</div>\n);\n',
  'app/split.txt': 'a\nb\n',
};

const EDITED: readonly (readonly [string, string, string])[] = [
  ['app/src/total.ts', 'let sum = 0;', 'let sum = 0;\n  const unused = "added";'],
  ['app/src/total.ts', 'sum * tax;', 'sum *\n    tax;'],
  ['app/src/Total.java', '  int sum(int[] values) {', '  int first;\n\n  int sum(int[] values) {'],
  ['app/src/Total.java', 'a "quoted" line', 'a changed line'],
  ['app/total.py', 'if prices: return sum(prices)', 'if prices:\n        return sum(prices,)'],
  ['app/total.go', 'if (a > b) {', 'if a > b {'],
  ['app/Total.kt', 'return sum', 'return sum;'],
  ['app/notes.txt', 'two', 'three'],
  ['outside.ts', '1', '2'],
  ['app/moved.py', 'first = 1\n        second = 2', 'second = 2\n        first = 1'],
  ['app/loop.go', 'i < 1', 'i < 2'],
  ['app/view.tsx', '1 / 2', '2 / 3'],
  ['app/split.txt', 'b', 'b\r@@ -9,2 +9,2 @@'],
];

type Answer = {
  readonly comparison: unknown;
  readonly workingTreeSha?: string;
  readonly changes: unknown;
  readonly changedLines: unknown[];
  readonly formatted: string[];
};

function engineAnswer(request: object): Answer {
  const requestFile = path.join(temporaryRoot('nitpicker-request-'), 'request.json');
  writeFileSync(requestFile, JSON.stringify(request));
  const output = execFileSync(engine ?? '', ['git-changes', '--request', requestFile], {
    encoding: 'utf8',
    stdio: ['ignore', 'pipe', 'pipe'],
  });
  return JSON.parse(output) as Answer;
}

function editedRepository(): { readonly root: string; readonly baseSha: string } {
  const { root, baseSha } = createGitRepository(BASE);
  for (const [file, from, to] of EDITED) {
    const target = path.join(root, file);
    writeFileSync(target, readFileSync(target, 'utf8').replace(from, to));
  }
  writeFiles(root, { 'app/new/place.ts': 'export const place = 1;\nexport const other = 3;\n' });
  rmSync(path.join(root, 'app/old/place.ts'));
  return { root, baseSha };
}

function plain(value: unknown): unknown {
  return JSON.parse(JSON.stringify(value));
}

describe.skipIf(engine === undefined)('what the engine reads from git', () => {
  it('is what the TypeScript reads: comparison, working tree, changes and changed lines', () => {
    const { root, baseSha } = editedRepository();
    const comparison = resolveComparison(root, baseSha);
    const headSha = captureWorkingTree(root, comparison.headSha);
    const range = { repositoryRoot: root, mergeBaseSha: comparison.mergeBaseSha, headSha };
    const changes = readRepositoryChanges(range);
    const inferredMoves = new Map([['old/place.ts', 'new/place.ts']]);
    const projects = [{ path: '.' }, { path: 'app', inferredMoves: [...inferredMoves] }];

    const answer = engineAnswer({ root, base: baseSha, capture: true, projects });

    expect(answer.comparison).toEqual(comparison);
    expect(answer.workingTreeSha).toBe(headSha);
    expect(answer.changes).toEqual({
      renames: changes.renames,
      added: [...changes.added],
      deleted: [...changes.deleted],
      touched: [...changes.touched],
    });
    expect(answer.changedLines).toEqual(
      plain([
        [...readChangedLines({ ...range, projectRelativePath: '.' }).values()],
        [...readChangedLines({ ...range, projectRelativePath: 'app', inferredMoves }).values()],
      ]),
    );
  });

  it('reads the text of a line as the TypeScript does', () => {
    const { root } = createGitRepository(BASE);
    const formatted = Object.entries(BASE).flatMap(([file, text]) =>
      [text, ...text.split('\n')].map((part) => ({ path: file, text: part })),
    );

    const answer = engineAnswer({ root, base: 'HEAD', formatted });

    expect(answer.formatted).toEqual(
      formatted.map((line) => formatAgnosticText(line.text, line.path)),
    );
  });

  it('refuses a base it cannot resolve with the same message', () => {
    const { root } = createGitRepository(BASE);
    fixtureGit(root, ['checkout', '-q', '--orphan', 'unrelated']);
    commit(root, 'unrelated');

    for (const base of ['missing', 'origin/missing', 'main']) {
      let message = '';
      try {
        resolveComparison(root, base);
      } catch (error) {
        message = (error as Error).message;
      }
      expect(() => engineAnswer({ root, base })).toThrow(message);
    }
  });
});
