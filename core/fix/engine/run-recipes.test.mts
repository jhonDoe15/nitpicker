import { existsSync, readFileSync, symlinkSync, writeFileSync } from 'node:fs';
import path from 'node:path';
import { describe, expect, it } from 'vitest';
import { useGitFixtures } from '../../diff/git/test-support/git-repository.mts';
import { writeFiles } from '../../diff/git/test-support/fixture-files.mts';
import {
  TROUBLESHOOTING_ANCHORS,
  withTroubleshooting,
} from '../../../shared/messages/troubleshooting.mts';
import { textOf } from '../../../shared/values/readers.mts';
import { MAX_PASSES } from './run-recipes.mts';
import { defineRecipes, runRecipes } from '../test-support/engine-views.mts';
import type { PlanFile, RecipeSpec } from '../test-support/engine-views.mts';
import { directWriter } from './writer.mts';

const { temporaryRoot } = useGitFixtures();

const RULE = { tool: 'demo', rule: 'shout' };
const DISK_FULL = 'a.txt: disk full';

type RunOptions = {
  readonly changed?: Readonly<Record<string, true>>;
  readonly selectedRules?: readonly string[];
  readonly accepts?: (name: string) => boolean;
};

function fixFailure(message: string) {
  return textOf(withTroubleshooting(message, TROUBLESHOOTING_ANCHORS.fixersFail));
}

function recipe(overrides: Pick<RecipeSpec, 'plan'> & Partial<RecipeSpec>): RecipeSpec {
  return {
    id: 'demo',
    rules: [RULE],
    presets: ['java'],
    scope: 'file',
    safety: 'safe',
    ...overrides,
  };
}

function wordFixes(
  word: string,
  replacement: string,
  { files }: { readonly files: readonly PlanFile[] },
) {
  return {
    fixes: files.flatMap(({ path: name, text }) => {
      const start = text.indexOf(word);
      return start === -1
        ? []
        : [
            {
              finding: { ...RULE, path: name, line: 1 },
              edits: [
                { type: 'replace', path: name, start, end: start + word.length, text: replacement },
              ],
            },
          ];
    }),
  };
}

const shout = recipe({ plan: (context) => wordFixes('quiet', 'LOUD', context) });

function project(files: Readonly<Record<string, string>>) {
  const root = temporaryRoot('nitpicker-recipes-');
  writeFiles(root, files);
  return root;
}

function run(root: string, recipes: readonly RecipeSpec[], options: RunOptions = {}) {
  const { changed, ...rest } = options;
  return runRecipes({
    projectRoot: root,
    writer: directWriter(root),
    files: Object.keys(changed ?? { 'a.txt': true }).map((name) => ({ path: name })),
    recipes: defineRecipes(recipes),
    preset: 'java',
    selectedRules: undefined,
    accepts: () => true,
    inputs: undefined,
    ...rest,
  });
}

function read(root: string, name: string) {
  return readFileSync(path.join(root, name), 'utf8');
}

describe('runRecipes', () => {
  it('applies every fix a safe recipe plans, pass after pass, and lists the findings', () => {
    const root = project({ 'a.txt': 'quiet quiet\n' });

    const result = run(root, [shout]);

    expect(read(root, 'a.txt')).toBe('LOUD LOUD\n');
    expect(result).toEqual({
      fixedFindings: ['a.txt:1 demo/shout (demo)', 'a.txt:1 demo/shout (demo)'],
      files: [{ path: 'a.txt' }],
      toolErrors: [],
      notes: [],
    });
  });
  it('lists the other findings a single fix also repairs', () => {
    const root = project({ 'a.txt': 'quiet\n' });
    const also = { ...RULE, path: 'a.txt', line: 7 };
    const both = recipe({
      plan: (context) => ({
        fixes: wordFixes('quiet', 'LOUD', context).fixes.map((fix) => ({
          ...fix,
          alsoFixes: [also],
        })),
      }),
    });

    expect(run(root, [both]).fixedFindings).toEqual([
      'a.txt:1 demo/shout (demo)',
      'a.txt:7 demo/shout (demo)',
    ]);
  });
  it('lists a finding once when two fixes both name it', () => {
    const root = project({ 'a.txt': 'quiet\n' });
    const also = { ...RULE, path: 'a.txt', line: 1 };
    const both = recipe({
      plan: (context) => ({
        fixes: wordFixes('quiet', 'LOUD', context).fixes.map((fix) => ({
          ...fix,
          alsoFixes: [also, also],
        })),
      }),
    });

    expect(run(root, [both]).fixedFindings).toEqual(['a.txt:1 demo/shout (demo)']);
  });
  it('runs a review recipe only when one of its rules is selected, and then only those fixes', () => {
    const root = project({ 'a.txt': 'quiet\n' });
    const review = recipe({ safety: 'review', plan: shout.plan });

    expect(run(root, [review]).fixedFindings).toEqual([]);
    expect(read(root, 'a.txt')).toBe('quiet\n');
    expect(run(root, [review], { selectedRules: ['demo/other'] }).fixedFindings).toEqual([]);
    expect(run(root, [review], { selectedRules: ['demo/shout'] }).fixedFindings).toHaveLength(1);
    expect(read(root, 'a.txt')).toBe('LOUD\n');
  });
  it('hands the plan the project root and the file filter', () => {
    const root = project({ 'a.txt': 'quiet\n' });
    const seen: unknown[] = [];
    const spy = recipe({
      plan: ({ projectRoot, accepts }) => {
        seen.push([projectRoot, accepts('a.txt')]);
        return { fixes: [] };
      },
    });

    run(root, [spy]);

    expect(seen[0]).toEqual([root, true]);
  });
  it('skips recipes of other presets', () => {
    const root = project({ 'a.txt': 'quiet\n' });

    expect(run(root, [recipe({ presets: ['kotlin'], plan: shout.plan })]).fixedFindings).toEqual(
      [],
    );
  });
  it('skips the later of two overlapping fixes and lets the next pass plan it on the new text', () => {
    const root = project({ 'a.txt': 'quiet\n' });
    const whisper = recipe({
      id: 'whisper',
      plan: (context) => wordFixes('LOUD', 'hush', context),
    });

    const result = run(root, [
      shout,
      recipe({ id: 'mute', plan: (context) => wordFixes('quiet', '', context) }),
      whisper,
    ]);

    expect(read(root, 'a.txt')).toBe('hush\n');
    expect(result.fixedFindings).toEqual([
      'a.txt:1 demo/shout (demo)',
      'a.txt:1 demo/shout (whisper)',
    ]);
    expect(result.notes).toEqual([]);
  });
  it(`stops after ${String(MAX_PASSES)} passes and names the fixes it did not get to`, () => {
    const root = project({ 'a.txt': 'x' });
    const grow = recipe({
      plan: ({ files }) => ({
        fixes: files.map(({ path: name, text }) => ({
          finding: { ...RULE, path: name, line: 1 },
          edits: [{ type: 'replace', path: name, start: text.length, end: text.length, text: 'x' }],
        })),
      }),
    });

    const result = run(root, [grow]);

    expect(read(root, 'a.txt')).toBe('x'.repeat(MAX_PASSES + 1));
    expect(result.fixedFindings).toHaveLength(MAX_PASSES);
    expect(result.notes).toEqual([
      `--fix left a.txt:1 demo/shout (demo) for a later run: ${String(MAX_PASSES)} passes did not get to it`,
    ]);
  });
  it('keeps the note of an applied fix after later passes plan again', () => {
    const root = project({ 'a.txt': 'loud\n' });
    const noted = recipe({
      plan: (context) => {
        const planned = wordFixes('loud', 'LOUD', context);
        return { fixes: planned.fixes.map((fix) => ({ ...fix, note: 'kept the case' })) };
      },
    });

    const result = run(root, [noted]);

    expect(read(root, 'a.txt')).toBe('LOUD\n');
    expect(result.notes).toEqual(['--fix applied a.txt:1 demo/shout (demo): kept the case']);
  });
  it('leaves a file that changed after the plan read it, and says so', () => {
    const root = project({ 'a.txt': 'quiet\n' });
    const racing = recipe({
      plan: (context) => {
        const planned = wordFixes('quiet', 'LOUD', context);
        writeFileSync(path.join(root, 'a.txt'), 'quiet, edited\n');
        return planned;
      },
    });

    const result = run(root, [racing]);

    expect(read(root, 'a.txt')).toBe('quiet, edited\n');
    expect(result.fixedFindings).toEqual([]);
    expect(result.notes).toEqual(['--fix left a.txt as is: the file changed while --fix ran']);
  });
  it('turns a recipe that edits outside the project or an unchanged file into a tool error', () => {
    const root = project({ 'a.txt': 'quiet\n', 'b.txt': 'quiet\n' });
    const outside = recipe({
      id: 'outside',
      plan: () => ({
        fixes: [
          {
            finding: { ...RULE, path: 'a.txt', line: 1 },
            edits: [{ type: 'write', path: '../escape.txt', text: 'x' }],
          },
        ],
      }),
    });
    const unchanged = recipe({
      id: 'unchanged',
      plan: ({ read: readFile }) =>
        wordFixes('quiet', 'LOUD', { files: [{ path: 'b.txt', text: readFile('b.txt') }] }),
    });

    const result = run(root, [outside, unchanged, recipe({ id: 'kept', plan: shout.plan })]);

    expect(result.toolErrors).toEqual([
      {
        tool: 'fix-recipe outside',
        snapshot: 'fix',
        message: fixFailure(`../escape.txt is outside ${root}`),
      },
      {
        tool: 'fix-recipe unchanged',
        snapshot: 'fix',
        message: fixFailure('b.txt is not a changed file'),
      },
    ]);
    expect(existsSync(path.join(root, '..', 'escape.txt'))).toBe(false);
    expect([read(root, 'a.txt'), read(root, 'b.txt')]).toEqual(['LOUD\n', 'quiet\n']);
  });
  it('lets a project recipe edit a file it read, and refuses files --fix does not cover', () => {
    const root = project({ 'a.txt': 'quiet\n', 'b.txt': 'quiet\n', 'skip.txt': 'quiet\n' });
    const wide = recipe({
      scope: 'project',
      plan: ({ read: readFile }) =>
        wordFixes('quiet', 'LOUD', {
          files: ['b.txt', 'skip.txt'].map((name) => ({ path: name, text: readFile(name) })),
        }),
    });

    const result = run(root, [wide], { accepts: (name: string) => name !== 'skip.txt' });

    expect(result.toolErrors.map(({ message }) => message)).toEqual([
      fixFailure('skip.txt is outside the files --fix covers'),
    ]);
    expect(read(root, 'b.txt')).toBe('quiet\n');
    const narrow = recipe({
      scope: 'project',
      plan: ({ read: readFile }) =>
        wordFixes('quiet', 'LOUD', { files: [{ path: 'b.txt', text: readFile('b.txt') }] }),
    });
    expect(run(root, [narrow]).fixedFindings).toEqual(['b.txt:1 demo/shout (demo)']);
    expect(read(root, 'b.txt')).toBe('LOUD\n');
  });
  it('turns a throwing recipe into a tool error and still applies the others', () => {
    const root = project({ 'a.txt': 'quiet\n' });
    const broken = recipe({
      id: 'broken',
      plan: () => {
        throw new Error('parse failed');
      },
    });

    const result = run(root, [broken, recipe({ id: 'kept', plan: shout.plan })]);

    expect(result.toolErrors).toEqual([
      { tool: 'fix-recipe broken', snapshot: 'fix', message: fixFailure('parse failed') },
    ]);
    expect(read(root, 'a.txt')).toBe('LOUD\n');
  });
  it('moves, deletes and creates files, and follows a moved file into the next pass', () => {
    const root = project({ 'a.txt': 'quiet\n', 'old.txt': 'gone\n' });
    const reshape = recipe({
      scope: 'project',
      plan: ({ files }) => ({
        fixes: files
          .filter(({ path: name }) => name === 'a.txt')
          .flatMap(() => [
            {
              finding: { ...RULE, path: 'a.txt', line: 1 },
              edits: [{ type: 'move', from: 'a.txt', to: 'dir/b.txt' }],
            },
            {
              finding: { ...RULE, path: 'old.txt', line: 1 },
              edits: [{ type: 'delete', path: 'old.txt' }],
            },
            {
              finding: { ...RULE, path: 'new.txt', line: 1 },
              edits: [{ type: 'write', path: 'new.txt', text: 'n\n' }],
            },
          ]),
      }),
    });

    const result = run(root, [reshape, recipe({ id: 'then', plan: shout.plan })], {
      changed: { 'a.txt': true, 'old.txt': true },
    });

    expect([existsSync(path.join(root, 'a.txt')), existsSync(path.join(root, 'old.txt'))]).toEqual([
      false,
      false,
    ]);
    expect([read(root, 'dir/b.txt'), read(root, 'new.txt')]).toEqual(['LOUD\n', 'n\n']);
    expect(result).toEqual({
      fixedFindings: [
        'a.txt:1 demo/shout (demo)',
        'new.txt:1 demo/shout (demo)',
        'old.txt:1 demo/shout (demo)',
        'dir/b.txt:1 demo/shout (then)',
      ],
      files: [{ path: 'dir/b.txt' }, { path: 'old.txt' }],
      toolErrors: [],
      notes: [],
    });
  });
  it('counts no fix that leaves the text as it is', () => {
    const root = project({ 'a.txt': 'quiet\n' });
    const same = recipe({ plan: (context) => wordFixes('quiet', 'quiet', context) });

    expect(run(root, [same])).toEqual({
      fixedFindings: [],
      files: [{ path: 'a.txt' }],
      toolErrors: [],
      notes: [],
    });
  });
  it('refuses a write through a symbolic link to a folder outside the project', () => {
    const root = project({ 'a.txt': 'quiet\n' });
    const elsewhere = temporaryRoot('nitpicker-recipes-elsewhere-');
    symlinkSync(elsewhere, path.join(root, 'link'));
    const escape = recipe({
      scope: 'project',
      plan: () => ({
        fixes: [
          {
            finding: { ...RULE, path: 'a.txt', line: 1 },
            edits: [{ type: 'write', path: 'link/New.java', text: 'x' }],
          },
        ],
      }),
    });

    expect(run(root, [escape]).toolErrors).toEqual([
      {
        tool: 'fix-recipe demo',
        snapshot: 'fix',
        message: fixFailure(`link/New.java is outside ${root} through a symbolic link`),
      },
    ]);
    expect(existsSync(path.join(elsewhere, 'New.java'))).toBe(false);
  });
});

describe('runRecipes failures', () => {
  function run(overrides: Pick<RecipeSpec, 'plan'>, errors: readonly string[] = []) {
    const root = temporaryRoot('nitpicker-run-recipes-');
    writeFiles(root, { 'a.txt': 'quiet\n' });
    return runRecipes({
      projectRoot: root,
      files: [{ path: 'a.txt' }],
      recipes: defineRecipes([recipe(overrides)]),
      preset: 'java',
      selectedRules: undefined,
      accepts: () => true,
      writer: {
        projectRoot: root,
        apply: () => ({ applied: [], changedMeanwhile: [], errors: [...errors] }),
      },
      inputs: undefined,
    });
  }

  it('reports a recipe whose plan lists no fixes', () => {
    const { toolErrors } = run({
      plan: () => Object.defineProperty({ fixes: [] }, 'fixes', { value: undefined }),
    });

    expect(toolErrors).toEqual([
      {
        tool: 'fix-recipe demo',
        snapshot: 'fix',
        message: fixFailure('recipe demo returned no fixes list'),
      },
    ]);
  });
  it('reports the files the writer could not write', () => {
    const { toolErrors } = run({ plan: () => ({ fixes: [] }) }, [DISK_FULL]);

    expect(toolErrors).toEqual([
      {
        tool: 'fix-apply',
        snapshot: 'fix',
        message: fixFailure(`--fix could not write ${DISK_FULL}`),
      },
    ]);
  });
});
