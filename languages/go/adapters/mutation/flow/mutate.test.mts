import { readFileSync } from 'node:fs';
import path from 'node:path';
import { describe, expect, it } from 'vitest';
import {
  commit,
  useGitFixtures,
} from '../../../../../core/diff/git/test-support/git-repository.mts';
import { writeFiles } from '../../../../../core/diff/git/test-support/fixture-files.mts';
import { fieldOf, listOf, parseJson } from '../../../../../shared/values/readers.mts';
import { createGoContext } from '../../go-steps.mts';
import { mutate } from '../go-mutation.mts';
import { event, FEE, fakeGo, PACKAGE } from './test-support/fake-go.mts';

const ALLOWED_FORM = 'Restore the assertion that caught it, or add one.';
const { temporaryRoot, createGitRepository } = useGitFixtures();
const FILES = { 'go.mod': 'module example.com/shop\n', 'shop/fee.go': FEE };
const BASE = { ...FILES, 'shop/fee_test.go': 'package shop\n\nfunc a() {}\n' };

const passing = [event('run', { Test: 'TestFee' }), event('pass', { Elapsed: 2 })].join('\n');
const failing = [event('run', { Test: 'TestFee' }), event('fail', { Test: 'TestFee' })].join('\n');

function weakening(change: string) {
  return `This change weakened the tests of shop/fee.go: the base tests caught this EqualityOperator mutant ${change}. ${ALLOWED_FORM}`;
}

function mutant(line: number, extra: object = {}) {
  const start = FEE.indexOf('>');
  return {
    file: 'shop/fee.go',
    line,
    column: 11,
    start,
    end: start + 1,
    operator: 'EqualityOperator',
    original: '>',
    replacement: '>=',
    ...extra,
  };
}

function weakened() {
  const base = createGitRepository(BASE);
  const head = createGitRepository(BASE);
  writeFiles(head.root, { 'shop/fee_test.go': 'package shop\n' });
  commit(head.root, 'head');
  return { baselineRoot: base.root, projectRoot: head.root };
}

function mutated(
  roots: { projectRoot: string; baselineRoot?: string },
  fake: Parameters<typeof fakeGo>[0],
) {
  const reportRoot = temporaryRoot('go-mutation-report-');
  mutate(
    createGoContext({
      projectRoot: roots.projectRoot,
      reportRoot,
      environment: { XDG_CACHE_HOME: temporaryRoot('go-cache-') },
      policy: { baselineRoot: roots.baselineRoot },
      spawn: fakeGo(fake),
    }),
  );
  const report = parseJson(readFileSync(path.join(reportRoot, 'mutation.json'), 'utf8'));
  return {
    statuses: listOf(fieldOf(report, 'results')).map((result) => fieldOf(result, 'status')),
    weakened: listOf(fieldOf(report, 'weakened')),
  };
}

function survivingInHead(baseStatus: number) {
  return (args: readonly string[], cwd: string, baseRoot: string) =>
    args.some((arg) => arg.startsWith('-overlay='))
      ? { status: cwd === baseRoot ? baseStatus : 0, text: passing }
      : { status: 0, text: passing };
}

describe('mutating a whole module', () => {
  const project = () => ({ projectRoot: createGitRepository(FILES).root });

  it.each([
    ['survives when the tests pass', { status: 0, text: passing }, 'Survived'],
    ['is killed when a test fails', { status: 1, text: failing }, 'Killed'],
    ['does not compile when no test ran', { status: 2, text: '' }, 'CompileError'],
    [
      'times out when a test ran too long',
      { status: 1, text: `${failing}\n${event('output', { Output: 'panic: test timed out' })}` },
      'Timeout',
    ],
  ])('says a mutant %s', (_case, outcome, status) => {
    const { statuses } = mutated(project(), {
      mutants: () => [mutant(4)],
      events: (args) =>
        args.some((arg) => arg.startsWith('-overlay=')) ? outcome : { status: 0, text: passing },
    });
    expect(statuses).toEqual([status]);
  });

  it('says a mutant times out when go test is stopped', () => {
    const error = Object.assign(new Error('stopped'), { code: 'ETIMEDOUT' });
    const { statuses } = mutated(project(), {
      mutants: () => [mutant(4)],
      events: (args) =>
        args.some((arg) => arg.startsWith('-overlay='))
          ? { status: 1, text: '', error }
          : { status: 0, text: event('pass') },
    });
    expect(statuses).toEqual(['Timeout']);
  });

  it('runs the tests of another package that has no baseline time', () => {
    const { statuses } = mutated(project(), {
      mutants: () => [mutant(4)],
      testers: `example.com/shop/api.test\t${PACKAGE}`,
      events: () => ({ status: 0, text: passing }),
    });
    expect(statuses).toEqual(['Survived']);
  });

  it('does not run mutants of packages whose tests fail without them', () => {
    const { statuses } = mutated(project(), {
      mutants: () => [mutant(4), mutant(5)],
      events: () => ({ status: 1, text: failing }),
    });
    expect(statuses).toEqual(['Skipped', 'Skipped']);
  });

  it('finds no test for a mutant of a package without testers', () => {
    const { statuses } = mutated(project(), {
      mutants: () => [mutant(4)],
      testers: 'example.com/shop/api',
      events: () => ({ status: 0, text: passing }),
    });
    expect(statuses).toEqual(['NoCoverage']);
  });

  it('fails when the tests cannot be run at all', () => {
    expect(() =>
      mutated(project(), {
        mutants: () => [mutant(4)],
        events: () => ({ status: 1, text: '' }),
      }),
    ).toThrow('go test exited 1');
  });
});

describe('mutating next to weaker tests', () => {
  function run(mutants: readonly object[], baseStatus = 1) {
    const roots = weakened();
    const events = survivingInHead(baseStatus);
    return mutated(roots, {
      mutants: () => mutants,
      events: (args, cwd) => events(args, cwd, roots.baselineRoot),
    });
  }

  it('reports a mutant the base tests caught and the new tests let live', () => {
    const [finding] = run([mutant(4)]).weakened;
    const identity = fieldOf(finding, 'identity');
    expect(identity).toBeTypeOf('string');
    expect(finding).toEqual({
      tool: 'mutation',
      rule: 'mutant-survived',
      path: 'shop/fee.go',
      identity,
      message: weakening('(`>` replaced with `>=`), but it survives now'),
      allowedForm: ALLOWED_FORM,
      classification: 'enforceable',
      location: { line: 4, column: 11 },
    });
  });

  it('cuts a long replaced expression and shows an empty one', () => {
    const long = mutant(4, { original: 'a'.repeat(90), replacement: ' ', function: 'Fee' });
    const [finding] = run([long]).weakened;
    expect(fieldOf(finding, 'message')).toBe(
      weakening(`(\`${'a'.repeat(80)}…\` replaced with \`''\` (nothing)), but it survives now`),
    );
    expect(finding).toHaveProperty('symbol', 'Fee');
  });

  it('reports nothing for a mutant the base tests did not catch either', () => {
    expect(run([mutant(4)], 0).weakened).toEqual([]);
  });
});

describe('which base tests are compared', () => {
  function compared(testers: (cwd: string, baseRoot: string) => string) {
    const roots = weakened();
    const events = survivingInHead(1);
    return mutated(roots, {
      mutants: () => [mutant(4)],
      testers: (cwd) => testers(cwd, roots.baselineRoot),
      events: (args, cwd) => events(args, cwd, roots.baselineRoot),
    }).weakened;
  }

  const tested = `${PACKAGE}.test\t${PACKAGE}`;

  it('says no test runs the mutant any more', () => {
    const [finding] = compared((cwd, baseRoot) => (cwd === baseRoot ? tested : ''));
    expect(fieldOf(finding, 'message')).toBe(
      weakening('(`>` replaced with `>=`), but no test runs it now'),
    );
  });

  it('compares nothing when no base test ran the mutated file', () => {
    expect(compared(() => '')).toEqual([]);
  });

  it('does not take a new test file for a weaker one', () => {
    const base = createGitRepository(FILES);
    const head = createGitRepository(FILES);
    writeFiles(head.root, { 'shop/fee_test.go': 'package shop\n' });
    commit(head.root, 'head');
    const { weakened: findings } = mutated(
      { baselineRoot: base.root, projectRoot: head.root },
      { mutants: () => [mutant(4)], events: () => ({ status: 0, text: passing }) },
    );
    expect(findings).toEqual([]);
  });
});
