import { mkdtempSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import path from 'node:path';
import { afterEach, describe, expect, it, vi } from 'vitest';
import { fixtureGit, useGitFixtures } from '../../diff/git/test-support/git-repository.mts';
import { createJournal, journalWriter } from '../dry-run/journal.mts';
import { defineRecipes, runRecipes } from '../test-support/engine-views.mts';
import { createSnapshot } from '../engine/edits/snapshot.mts';
import type { PlanContext, RecipeSpec } from '../test-support/engine-views.mts';
import type { JournalEntry } from '../dry-run/journal-types.mts';
import { verifyFixes } from './verify-fixes.mts';

const roots: string[] = [];
const { createGitRepository } = useGitFixtures();

afterEach(() => {
  for (const root of roots.splice(0)) {
    rmSync(root, { recursive: true, force: true });
  }
});

function replacing(
  id: string,
  rule: string,
  from: string,
  to: string,
  names: readonly string[],
): RecipeSpec {
  return {
    id,
    rules: [{ tool: 't', rule }],
    presets: ['java'],
    scope: 'file',
    safety: 'safe',
    plan: ({ files }: PlanContext) => ({
      fixes: files
        .filter(({ path: name, text }) => names.includes(name) && text.includes(from))
        .map(({ path: name, text }) => ({
          finding: { tool: 't', rule, path: name, line: 1 },
          edits: [
            {
              type: 'replace',
              path: name,
              start: text.indexOf(from),
              end: text.indexOf(from) + from.length,
              text: to,
            },
          ],
        })),
    }),
  };
}

function project(files: Readonly<Record<string, string>>) {
  const root = mkdtempSync(path.join(tmpdir(), 'nitpicker-verify-'));
  roots.push(root);
  for (const [name, text] of Object.entries(files)) {
    writeFileSync(path.join(root, name), text);
  }
  return root;
}

function read(root: string, name: string) {
  return readFileSync(path.join(root, name), 'utf8');
}

function analyzeTree(root: string) {
  return vi.fn(() => {
    const names = ['a.txt', 'b.txt', 'c.txt', 'd.txt', 'e.txt', 'f.txt', 'g.txt'];
    const findings = names.flatMap((name) => {
      const text = readFileSync(path.join(root, name), 'utf8');
      const flags = [...text.matchAll(/FLAG:(\w+)\/([\w-]+)/gu)].map(([, tool, rule]) => ({
        tool,
        rule,
        path: name,
        classification: 'enforceable',
      }));
      return text.includes('BREAK_G')
        ? [
            ...flags,
            { tool: 'build', rule: 'compile-error', path: 'g.txt', classification: 'enforceable' },
          ]
        : flags;
    });
    return { findings };
  });
}

const FILES = {
  'a.txt': 'FLAG:t/a\n',
  'b.txt': 'FLAG:t/b\n',
  'c.txt': 'FLAG:t/c\n',
  'd.txt': 'x FLAG:t/d\n',
  'e.txt': 'FLAG:t/e\n',
  'f.txt': 'FLAG:t/f\n',
  'g.txt': 'fine\n',
};

function runAll(root: string, recipes: readonly RecipeSpec[]) {
  const journal = createJournal(root);
  runRecipes({
    projectRoot: root,
    files: Object.keys(FILES).map((name) => ({ path: name })),
    recipes: defineRecipes(recipes),
    preset: 'java',
    selectedRules: undefined,
    accepts: () => true,
    writer: journalWriter(journal),
    inputs: undefined,
  });
  return journal;
}

const GOOD = replacing('good', 'a', 'FLAG:t/a', 'ok', ['a.txt']);
const ADDS = replacing('adds', 'b', 'FLAG:t/b', 'FLAG:t/new', ['b.txt']);
const RECIPES = [
  GOOD,
  ADDS,
  replacing('breaks', 'c', 'FLAG:t/c', 'FLAG:build/compile-error', ['c.txt']),
  replacing('stays', 'd', 'x ', 'y ', ['d.txt']),
  replacing('also-good', 'e', 'FLAG:t/e', 'fine', ['e.txt']),
];

describe('verifyFixes without an analysis', () => {
  it('says why the fixes stay unverified', async () => {
    const root = project(FILES);

    expect(await verifyFixes({ journal: runAll(root, [GOOD]), analyze: 'none' })).toEqual({
      rolledBack: [],
      leftOut: [],
      notes: ['--fix could not verify the fixes: analyze is not a function'],
    });
  });
});

describe('verifyFixes in full mode', () => {
  it('rolls back every recipe when a test starts failing in a file none of them changed', async () => {
    const root = project(FILES);
    const journal = runAll(root, [GOOD]);
    const analyze = () => ({
      findings:
        read(root, 'a.txt') === 'ok\n'
          ? [{ tool: 'tests', rule: 'failed', path: 'g.txt', classification: 'enforceable' }]
          : [],
    });

    const narrow = await verifyFixes({ journal: runAll(project(FILES), [GOOD]), analyze });
    const { rolledBack } = await verifyFixes({ journal, analyze, mode: 'full' });

    expect([narrow.rolledBack, rolledBack.map(({ recipe }) => recipe)]).toEqual([[], ['good']]);
  });
});

describe('verifyFixes', () => {
  it('rolls back the recipes that make things worse and keeps the others', async () => {
    const root = project(FILES);
    const journal = runAll(root, RECIPES);
    const analyze = analyzeTree(root);
    const { rolledBack, notes } = await verifyFixes({ journal, analyze });
    expect(rolledBack.map(({ recipe }) => recipe)).toEqual(['adds', 'breaks', 'stays']);
    expect(Object.fromEntries(Object.keys(FILES).map((name) => [name, read(root, name)]))).toEqual({
      ...FILES,
      'a.txt': 'ok\n',
      'e.txt': 'fine\n',
    });
    expect(notes).toEqual([
      '--fix rolled back adds (b.txt): adds t/new in b.txt',
      '--fix rolled back breaks (c.txt): breaks the compile or type check: new build/compile-error in c.txt',
      '--fix rolled back stays (d.txt): t/d is still reported in d.txt',
    ]);
    expect(journal.events.map(({ recipe }) => recipe)).toEqual(['good', 'also-good']);
  });

  it('leaves the verified tree as the fixes made it, even though the baseline run reverts it', async () => {
    const root = project(FILES);
    const journal = runAll(root, [GOOD]);
    const seen: string[] = [];
    await verifyFixes({
      journal,
      analyze: (request: unknown) => {
        seen.push(read(root, 'a.txt'));
        return { findings: [], request };
      },
    });
    expect(seen).toEqual(['ok\n', 'FLAG:t/a\n']);
    expect(read(root, 'a.txt')).toBe('ok\n');
  });

  it('rolls back every recipe when the build breaks in a file none of them touched', async () => {
    const root = project(FILES);
    const journal = runAll(root, [
      replacing('good', 'a', 'FLAG:t/a', 'ok', ['a.txt']),
      replacing('culprit', 'f', 'FLAG:t/f', 'BREAK_G', ['f.txt']),
    ]);
    const { rolledBack } = await verifyFixes({ journal, analyze: analyzeTree(root) });
    expect(rolledBack.map(({ recipe }) => recipe)).toEqual(['good', 'culprit']);
    expect(read(root, 'a.txt')).toBe(FILES['a.txt']);
    expect(read(root, 'f.txt')).toBe(FILES['f.txt']);
  });

  it('rolls back every recipe that touched a file that broke', async () => {
    const root = project({ ...FILES, 'a.txt': 'FLAG:t/a FLAG:t/b\n' });
    const journal = runAll(root, [
      replacing('first', 'a', 'FLAG:t/a', 'FLAG:t/new', ['a.txt']),
      replacing('second', 'b', 'FLAG:t/b', 'ok', ['a.txt']),
    ]);
    const { rolledBack } = await verifyFixes({ journal, analyze: analyzeTree(root) });
    expect(rolledBack.map(({ recipe }) => recipe)).toEqual(['first', 'second']);
    expect(read(root, 'a.txt')).toBe('FLAG:t/a FLAG:t/b\n');
  });

  it('does not run an analyzer when no recipe fixed anything', async () => {
    const root = project(FILES);
    const analyze = analyzeTree(root);
    const result = await verifyFixes({ journal: createJournal(root), analyze });
    expect(result).toEqual({ rolledBack: [], leftOut: [], notes: [] });
    expect(analyze).not.toHaveBeenCalled();
  });

  it('keeps every fix and says so when the analyzers fail', async () => {
    const root = project(FILES);
    const journal = runAll(root, [ADDS]);
    const { rolledBack, notes } = await verifyFixes({
      journal,
      analyze: () => ({ findings: [], errors: ['java: boom'] }),
    });
    expect(rolledBack).toEqual([]);
    expect(notes).toEqual(['--fix could not verify the fixes: java: boom']);
    expect(read(root, 'b.txt')).toBe('FLAG:t/new\n');
  });

  it('keeps every fix when the analysis throws', async () => {
    const root = project(FILES);
    const journal = runAll(root, [GOOD]);
    const analyze = () => {
      throw new Error('no analyzer reports the fixed rules');
    };
    expect((await verifyFixes({ journal, analyze })).notes).toEqual([
      '--fix could not verify the fixes: no analyzer reports the fixed rules',
    ]);
    expect(read(root, 'a.txt')).toBe('ok\n');
  });

  it('names the tools that no analyzer reports', async () => {
    const root = project(FILES);
    const journal = runAll(root, [GOOD]);
    const { notes } = await verifyFixes({
      journal,
      analyze: () => ({ findings: [], unmatched: ['t'] }),
    });
    expect(notes).toEqual(['--fix could not verify t: no analyzer reports it']);
  });

  it('asks the analyzers for the fixed tools and the touched files', async () => {
    const root = project(FILES);
    const journal = runAll(root, [GOOD]);
    const analyze = vi.fn(() => ({ findings: [] }));
    await verifyFixes({ journal, analyze, mode: 'full' });
    expect(analyze).toHaveBeenCalledWith({ tools: ['t'], files: ['a.txt'], mode: 'full' });
  });

  it('puts a path back into the git index when it rolls back a recipe that untracked it', async () => {
    const { root } = createGitRepository({ '.env': 'A=1\n', 'a.txt': 'a\n' });
    const journal = createJournal(root);
    const finding = { tool: 't', rule: 'x', path: '.env', line: 1 };
    const entries: JournalEntry[] = [
      {
        name: '.env',
        recipe: 'untrack',
        safety: 'review',
        fix: { finding, edits: [{ type: 'untrack', path: '.env' }] },
      },
    ];
    journalWriter(journal).apply(createSnapshot(root, ['.env']), entries);
    const worse = { tool: 't', rule: 'new', path: '.env', classification: 'enforceable' };
    const analyze = vi
      .fn()
      .mockReturnValueOnce({ findings: [worse] })
      .mockReturnValue({ findings: [] });

    const { rolledBack } = await verifyFixes({ journal, analyze });

    expect(rolledBack.map(({ recipe }) => recipe)).toEqual(['untrack']);
    expect(fixtureGit(root, ['ls-files'])).toBe('.env\na.txt\n');
  });

  it('keeps a recipe whose file the user edited meanwhile and says so', async () => {
    const root = project(FILES);
    const journal = runAll(root, [ADDS]);
    writeFileSync(path.join(root, 'b.txt'), 'FLAG:t/new\nmine\n');

    const { rolledBack, notes } = await verifyFixes({ journal, analyze: analyzeTree(root) });

    expect(rolledBack).toEqual([]);
    expect(notes).toEqual([
      '--fix could not roll back adds (b.txt): a file changed while --fix ran, left as is',
    ]);
    expect(read(root, 'b.txt')).toBe('FLAG:t/new\nmine\n');
    expect(journal.events).toHaveLength(1);
  });
});
