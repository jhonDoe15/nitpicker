import { describe, expect, it, vi } from 'vitest';
import {
  collectEngineNotices,
  noteEngineFailure,
  noteEngineNotice,
  noteStoredNotices,
  reportWithEngineNotices,
  noteFailedEngine,
  noteMissingEngine,
  withEngineNotices,
} from './notice-scope.mts';
import { ENGINE_UNAVAILABLE_RULE, noticeFor } from './engine-notices.mts';

const LINT = { step: 'lint', tool: 'eslint', label: 'ESLint', unchecked: 'The lint rules' };
const STANDARDS = {
  step: 'standards',
  tool: 'standards',
  label: 'ESLint',
  unchecked: 'The standards',
};

describe('engine notice scopes', () => {
  it('keeps one notice per step, failed when a call failed, as run notes and tool errors', async () => {
    const { value, runNotes, failures } = await withEngineNotices(() => {
      noteMissingEngine(STANDARDS);
      noteMissingEngine(LINT);
      noteFailedEngine(LINT, 'typescript-lint', { status: 2, stderr: 'boom\n' });
      noteMissingEngine(LINT);
      return Promise.resolve('done');
    });

    expect(value).toBe('done');
    expect(runNotes.map(({ tool }) => tool)).toEqual(['standards']);
    expect(failures.map(({ tool, identity, message }) => [tool, identity, message])).toEqual([
      [
        'eslint',
        'engine-unavailable:lint',
        'The lint rules did not run: the engine failed: typescript-lint ended with status 2: boom. ' +
          'nitpicker does not start ESLint in their place; install or fix the engine to check them.',
      ],
    ]);
  });

  it('keeps the notices of concurrent scopes apart', async () => {
    const [lint, standards] = await Promise.all([
      withEngineNotices(async () => {
        await Promise.resolve();
        noteMissingEngine(LINT);
      }),
      withEngineNotices(async () => {
        await Promise.resolve();
        noteMissingEngine(STANDARDS);
      }),
    ]);

    expect([
      lint.runNotes.map(({ tool }) => tool),
      standards.runNotes.map(({ tool }) => tool),
    ]).toEqual([['eslint'], ['standards']]);
  });

  it('warns once per step about a notice outside a scope and keeps it out of later scopes', async () => {
    const warn = vi.spyOn(process, 'emitWarning').mockImplementation(() => undefined);
    const outside = { ...LINT, step: 'outside' };
    noteEngineNotice(noticeFor(outside, 'off'));
    noteEngineNotice(noticeFor(outside, 'off'));

    expect((await withEngineNotices(() => Promise.resolve())).runNotes).toEqual([]);
    expect(warn.mock.calls.map(([message]) => String(message).split(':')[0])).toEqual([
      'The lint rules did not run',
    ]);
    warn.mockRestore();
  });

  it('hands the notices of another process on to the scope of the run', async () => {
    const { value, notices } = collectEngineNotices(() => {
      noteMissingEngine(STANDARDS);
      noteEngineFailure(LINT, 'the engine ended with status 1');
      return 'done';
    });
    const stored: unknown = JSON.parse(JSON.stringify(notices));

    const run = await withEngineNotices(() => {
      noteStoredNotices(stored);
      noteStoredNotices([{ label: 'without a step' }]);
      noteStoredNotices(undefined);
      return Promise.resolve();
    });

    expect(value).toBe('done');
    expect(run.runNotes.map(({ tool }) => tool)).toEqual(['standards']);
    expect(run.failures.map(({ identity }) => identity)).toEqual(['engine-unavailable:lint']);
  });

  it('records a failure with its reason as written', async () => {
    const { failures } = await withEngineNotices(() => {
      noteEngineFailure(LINT, 'the engine ended with status 1');
      return Promise.resolve();
    });

    expect(failures.map(({ message }) => message.split('.')[0])).toEqual([
      'The lint rules did not run: the engine ended with status 1',
    ]);
  });
});

describe('reportWithEngineNotices', () => {
  it('adds what did not run as run notes and a failed step as a tool error of its own tool', () => {
    const report = reportWithEngineNotices(() => {
      noteMissingEngine(STANDARDS);
      noteEngineFailure(LINT, 'the engine ended with status 1');
      return { findings: [{ rule: 'own' }] };
    });

    expect(report.runNotes?.map(({ tool }) => tool)).toEqual(['standards']);
    expect(report.findings.map((found) => [found.rule, 'tool' in found && found.tool])).toEqual([
      ['own', false],
      [ENGINE_UNAVAILABLE_RULE, 'eslint'],
    ]);
  });

  it('leaves the report of a run without notices as it is', () => {
    expect(reportWithEngineNotices(() => ({ findings: [], section: 1 }))).toEqual({
      findings: [],
      section: 1,
    });
  });
});
