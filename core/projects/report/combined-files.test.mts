import { existsSync, mkdirSync, writeFileSync } from 'node:fs';
import path from 'node:path';
import { describe, expect, it } from 'vitest';
import { useGitFixtures } from '../../diff/git/test-support/git-repository.mts';
import { writeFiles } from '../../diff/git/test-support/fixture-files.mts';
import { clearStaleProjectReports } from './combined-files.mts';
import { SUMMARY_FILE } from './combined-summary.mts';
import type { MonorepoPlan } from '../project-types.mts';

const git = useGitFixtures();
const PLAN: MonorepoPlan = {
  root: '/repo',
  repositoryRoot: '/repo',
  prefix: '.',
  rootConfig: {},
  source: 'declared',
  projects: [],
  undeclared: [],
};

function cleared(summary: string | undefined, folders: readonly string[] = []) {
  const top = git.temporaryRoot('nitpicker-stale-');
  const outputRoot = path.join(top, 'out');
  mkdirSync(outputRoot);
  writeFiles(top, Object.fromEntries(folders.map((folder) => [`${folder}/keep`, ''])));
  if (summary !== undefined) {
    writeFileSync(path.join(outputRoot, SUMMARY_FILE), summary);
  }
  const seen: string[] = [];
  clearStaleProjectReports({
    outputRoot,
    plan: PLAN,
    clearReports: (folder) => seen.push(path.relative(outputRoot, folder)),
  });
  return { top, seen };
}

function summaryOf(...reports: readonly unknown[]): string {
  return JSON.stringify({ projects: reports.map((report) => ({ report })) });
}

describe('the reports of projects that are gone', () => {
  it('has nothing to clear without a readable list of the last run', () => {
    const summaries = [undefined, '{', '1', '{}', '{"projects":1}', '{"projects":[1,null]}'];

    expect(summaries.map((text) => cleared(text).seen)).toEqual(summaries.map(() => []));
  });

  it('clears each listed folder inside the output, and removes the ones left empty', () => {
    const { top, seen } = cleared(summaryOf('a/b', '../outside', 'gone', 7), ['outside']);

    expect([seen, existsSync(path.join(top, 'outside', 'keep'))]).toEqual([['a/b', 'gone'], true]);
  });

  it('keeps a folder that still holds a file and drops the empty parents', () => {
    const summary = summaryOf('full/b', 'empty/deeper');
    const { top, seen } = cleared(summary, ['out/full/b']);
    mkdirSync(path.join(top, 'out', 'empty', 'deeper'), { recursive: true });
    clearStaleProjectReports({
      outputRoot: path.join(top, 'out'),
      plan: PLAN,
      clearReports: () => undefined,
    });

    expect([
      seen,
      existsSync(path.join(top, 'out', 'full', 'b')),
      existsSync(path.join(top, 'out', 'empty')),
    ]).toEqual([['full/b', 'empty/deeper'], true, false]);
  });
});
