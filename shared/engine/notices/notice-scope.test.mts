import { describe, expect, it } from 'vitest';
import {
  noteEngineNotice,
  noteFailedEngine,
  noteMissingEngine,
  withEngineNotices,
} from './notice-scope.mts';
import { noticeFor } from './engine-notices.mts';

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

  it('drops a notice outside a scope', async () => {
    noteEngineNotice(noticeFor(LINT, 'off'));

    expect((await withEngineNotices(() => Promise.resolve())).runNotes).toEqual([]);
  });
});
