import { mkdirSync, mkdtempSync, readFileSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import path from 'node:path';
import { describe, expect, it } from 'vitest';
import {
  DOM_GLOBAL_NAMES,
  STUBBABLE_DOM_GLOBALS,
} from '../../rules/test-runtime/environment/dom-globals.mts';
import { TEST_ENGINE_RULES } from './test-rule-facts.mts';

const project = { root: '/project', environment: {} };

function conditionOf(rule: string, kind: string): (value: string, filename: string) => boolean {
  const found = TEST_ENGINE_RULES.find(([name]) => name === rule)?.[1].conditions?.[kind];
  if (found === undefined) {
    throw new Error(`${rule} has no ${kind} condition`);
  }
  return found;
}

function factsOf(rule: string, filename: string, options: readonly unknown[] = []) {
  const entry = TEST_ENGINE_RULES.find(([name]) => name === rule)?.[1];
  return { ...entry?.settings?.(options, project), ...entry?.facts?.(filename, options, project) };
}

describe('facts of the test rules on the engine', () => {
  it('marks a file under a test root integration folder as an integration test', () => {
    expect(
      factsOf(
        'integration-test-uses-approved-harness',
        'C:\\project\\test\\integration\\a.test.ts',
      ),
    ).toEqual({
      integration: 'true',
      'approved-functions': 'null',
      'approved-subprocesses': 'null',
    });
  });

  it('passes the approved harness names on', () => {
    const facts = factsOf('integration-test-uses-approved-harness', '/project/src/a.test.ts', [
      { approvedFunctions: ['boot'], approvedSubprocesses: [] },
    ]);
    expect(facts).toEqual({
      integration: 'false',
      'approved-functions': '["boot"]',
      'approved-subprocesses': '[]',
    });
  });

  it('gives the words of the chosen runner', () => {
    expect(
      factsOf('no-fixed-sleep-synchronization', '/project/test/a.test.ts', [{ runner: 'node' }]),
    ).toEqual({
      'wait-on-condition': 'an awaited event or promise, or mock.timers.tick',
      'advance-fake-time': 'mock.timers.tick',
      fixture: 'false',
    });
  });

  it('passes on whether tests run concurrently by default', () => {
    const file = '/project/test/a.test.ts';
    expect(factsOf('no-worker-state-in-concurrent-tests', file, [{ concurrent: true }])).toEqual({
      concurrent: 'true',
    });
    expect(factsOf('no-worker-state-in-concurrent-tests', file)).toEqual({ concurrent: 'false' });
  });

  it('passes on whether the runner restores every mock', () => {
    const file = '/project/test/a.test.ts';
    expect(factsOf('no-uncleared-shared-mock', file, [{ restoresAll: true }])).toEqual({
      'restores-all': 'true',
    });
  });

  it('passes on whether network calls are checked', () => {
    expect(
      factsOf('no-real-time-random-or-network', '/project/test/a.test.ts', [{ network: true }]),
    ).toEqual({
      'fake-clock': '`vi.useFakeTimers()` and `vi.setSystemTime(...)`',
      'fix-random': '`vi.spyOn(Math, "random")`',
      network: 'true',
    });
  });

  it('tells a file the runner collects from one it does not', () => {
    expect(factsOf('no-uncollected-tests', '/project/test/a.test.ts')).toEqual({
      'collect-it': 'Rename it `*.test.ts` (or `*.spec.ts`).',
      collected: 'true',
    });
    expect(factsOf('no-uncollected-tests', '/project/test/helpers/a.ts')).toEqual({
      'collect-it': 'Rename it `*.test.ts` (or `*.spec.ts`).',
      collected: 'false',
    });
  });

  it('keeps only production modules as mocked subjects and setup imports', () => {
    const subject = conditionOf('no-mocking-subject-under-test', 'production-subject');
    expect(subject('../src/orders', 'C:\\project\\test\\a.test.ts')).toBe(true);
    expect(subject('./helpers/build', '/project/test/a.test.ts')).toBe(false);
    const otherImport = conditionOf(
      'no-mocking-subject-under-test',
      'other-import-is-not-production',
    );
    expect(otherImport('vitest', '/project/test/a.test.ts')).toBe(true);
    expect(otherImport('../src/logger', '/project/test/a.test.ts')).toBe(false);
    const setup = conditionOf('no-production-imports-in-setup-files', 'production-module');
    expect(setup('../src/orders', '/project/test/setup.ts')).toBe(true);
    expect(setup('vitest', '/project/test/setup.ts')).toBe(false);
  });

  it('keeps a dropped callback only when its declaration is in a test helper', () => {
    const inTests = conditionOf('no-dropped-test-callback', 'declared-in-tests');
    expect(inTests('src/test-support/checks.ts', '/project/src/a.test.ts')).toBe(true);
    expect(inTests('src/a.test.ts', '/project/src/a.test.ts')).toBe(true);
    expect(inTests('src/library.ts', '/project/src/a.test.ts')).toBe(false);
    expect(inTests('../shared/test/checks.ts', '/project/src/a.test.ts')).toBe(false);
  });

  it.each(['bounded-container-teardown', 'container-pause-requires-finally-unpause'])(
    'skips the container teardown fixture module for %s',
    (rule) => {
      expect(factsOf(rule, '/project/test/fixtures/container-teardown.ts')).toEqual({
        fixture: 'true',
      });
      expect(factsOf(rule, '/project/test/a.test.ts')).toEqual({ fixture: 'false' });
    },
  );

  it('resolves the timeout ceilings of the test project for the file', () => {
    expect(factsOf('no-raised-test-timeout', '/project/test/a.test.ts')).toEqual({
      'test-ceiling': '10000',
      'hook-ceiling': '10000',
    });
    expect(factsOf('no-raised-test-timeout', '/project/test/a.e2e.test.ts')).toEqual({
      'test-ceiling': '180000',
      'hook-ceiling': '300000',
    });
    expect(factsOf('require-test-process-timeout', '/project/test/a.e2e.test.ts')).toEqual({
      timeout: '10000',
    });
  });

  it('passes the stub options of fake-timers-require-restore on', () => {
    expect(
      factsOf('fake-timers-require-restore', '/project/a.test.ts', [{ globals: true }]),
    ).toEqual({ globals: 'true', envs: 'false' });
    expect(factsOf('fake-timers-require-restore', '/project/a.test.ts')).toEqual({
      globals: 'false',
      envs: 'false',
    });
  });

  it('keeps the engine list of page globals as the plugin computes it', () => {
    const listed = readFileSync(
      new URL(
        '../../../../../../engine/src/typescript/rules/test_dom/evidence/dom_globals.txt',
        import.meta.url,
      ),
      'utf8',
    )
      .split('\n')
      .filter((name) => name !== '');
    const expected = [...STUBBABLE_DOM_GLOBALS]
      .sort()
      .map((name) => (DOM_GLOBAL_NAMES.has(name) ? name : `?${name}`));
    expect(listed).toEqual(expected);
  });

  it('gives the facts of the DOM environment rule for a runnable test file only', () => {
    const rule = 'no-unused-dom-environment';
    expect(factsOf(rule, '/project/src/a.ts')).toEqual({ runnable: 'false' });
    expect(
      factsOf(rule, '/project/test/a.test.ts', [
        {
          runner: 'mocha',
          environment: 'jsdom',
          globalDom: 'x/y',
          aliases: [{ find: '@', replacement: 'src' }],
        },
      ]),
    ).toEqual({
      runnable: 'true',
      runner: 'mocha',
      environment: 'jsdom',
      'global-dom': 'x/y',
      aliases: '[{"find":"@","replacement":"src"}]',
      setup: '',
    });
    const withSetup = factsOf(rule, '/project/test/a.test.ts', [
      { environment: 'jsdom', setupFiles: ['./setup.ts'] },
    ]);
    expect(withSetup['setup']).toBe(
      '{"environment":"jsdom","setupFiles":["./setup.ts"],"cwd":"/project"}',
    );
  });

  it('answers the DOM environment questions from the files on disk', () => {
    const root = mkdtempSync(path.join(tmpdir(), 'nitpicker-dom-facts-'));
    mkdirSync(path.join(root, 'src'));
    writeFileSync(path.join(root, 'src/pure.ts'), 'export const one = 1;\n');
    writeFileSync(path.join(root, 'src/dom.ts'), 'export const body = document.body;\n');
    writeFileSync(path.join(root, 'src/setup-dom.ts'), "import '@testing-library/jest-dom';\n");
    writeFileSync(path.join(root, 'src/setup-pure.ts'), 'export {};\n');
    const test = path.join(root, 'src/a.test.ts');
    const closure = conditionOf('no-unused-dom-environment', 'closure-without-dom');
    const ask = (specifier: string) => JSON.stringify({ specifiers: [specifier], aliases: [] });
    expect(closure(ask('./pure'), test)).toBe(true);
    expect(closure(ask('./dom'), test)).toBe(false);
    const setup = conditionOf('no-unused-dom-environment', 'setup-without-dom');
    const asked = (file: string) =>
      JSON.stringify({ environment: 'jsdom', setupFiles: [file], cwd: root });
    expect(setup(asked('./src/setup-pure.ts'), test)).toBe(true);
    expect(setup(asked('./src/setup-dom.ts'), test)).toBe(false);
  });

  it('falls back to empty facts when the DOM environment options name nothing', () => {
    const rule = 'no-unused-dom-environment';
    const bare = factsOf(rule, '/project/test/a.test.ts', ['not an object']);
    const jsdom = factsOf(rule, '/project/test/a.test.ts', [{ environment: 'jsdom' }]);

    expect(bare['environment']).toBe('');
    expect(bare['setup']).toBe('');
    expect(bare['aliases']).toBe('[]');
    expect(Object.hasOwn(bare, 'global-dom')).toBe(false);
    expect(jsdom['setup']).toBe('');
  });

  it('answers the DOM environment questions for a request that names nothing', () => {
    const closure = conditionOf('no-unused-dom-environment', 'closure-without-dom');
    const setup = conditionOf('no-unused-dom-environment', 'setup-without-dom');

    expect(closure('{}', '/project/src/a.test.ts')).toBe(true);
    expect(closure('7', '/project/src/a.test.ts')).toBe(true);
    expect(setup('7', '/project/src/a.test.ts')).toBe(true);
  });
});
