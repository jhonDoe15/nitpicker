import { describe, expect, it } from 'vitest';
import {
  noteFailedEngine,
  noteMissingEngine,
} from '../../../../../shared/engine/notices/notice-scope.mts';
import {
  TROUBLESHOOTING_ANCHORS,
  troubleshootingUrl,
} from '../../../../../shared/messages/troubleshooting.mts';
import { textOf } from '../../../../../shared/values/readers.mts';
import { writeAdapterReport } from '../output/adapter-output.mts';

const LINT = { step: 'lint', tool: 'eslint', label: 'ESLint', unchecked: 'The lint rules' };
const STANDARDS = {
  step: 'standards',
  tool: 'standards',
  label: 'ESLint',
  unchecked: 'The standards',
};

async function written(
  report: () => unknown,
): Promise<{ readonly code: number; readonly out: unknown }> {
  let text = '';
  const code = await writeAdapterReport(
    'failed',
    () => {
      report();
      return Promise.resolve({ findings: [] });
    },
    { stdout: { write: (piece: string) => (text += piece) }, stderr: { write: () => true } },
  );
  return { code, out: JSON.parse(text) };
}

describe('an analyzer report with engine notices', () => {
  it('carries the notices of an engine that was off as run notes', async () => {
    const { code, out } = await written(() => {
      noteMissingEngine(STANDARDS);
    });

    expect([code, out]).toEqual([
      0,
      {
        findings: [],
        runNotes: [
          {
            tool: 'standards',
            message:
              'The standards did not run: the engine is off (NITPICKER_ENGINE=off) or has no binary for this ' +
              'platform. nitpicker does not start ESLint in their place; install or fix the engine to check them.',
          },
        ],
      },
    ]);
  });

  it('turns a failed engine into a tool error', async () => {
    const { out } = await written(() => {
      noteFailedEngine(LINT, 'typescript-lint', { status: 1, stderr: '' });
    });

    expect(out).toEqual({
      findings: [
        {
          tool: 'eslint',
          rule: 'engine-unavailable',
          path: '.',
          identity: 'engine-unavailable:lint',
          message:
            'The lint rules did not run: the engine failed: typescript-lint ended with status 1. nitpicker does ' +
            'not start ESLint in their place; install or fix the engine to check them.',
          classification: 'tool-error',
        },
      ],
    });
  });

  it('adds nothing when the engine answered', async () => {
    expect((await written(() => undefined)).out).toEqual({ findings: [] });
  });

  it('names the notices after the analyzer and keeps the run notes of the report', async () => {
    let text = '';
    await writeAdapterReport(
      { failurePrefix: 'failed', args: ['--analyzer-name', 'eslint-lint'] },
      () => {
        noteMissingEngine(LINT);
        return Promise.resolve({
          findings: [],
          runNotes: [{ tool: 'eslint-lint', message: 'own note' }],
        });
      },
      { stdout: { write: (piece: string) => (text += piece) }, stderr: { write: () => true } },
    );

    const parsed: unknown = JSON.parse(text);
    expect(parsed).toEqual({
      findings: [],
      runNotes: [
        { tool: 'eslint-lint', message: 'own note' },
        {
          tool: 'eslint-lint',
          message:
            'The lint rules did not run: the engine is off (NITPICKER_ENGINE=off) or has no binary for this ' +
            'platform. nitpicker does not start ESLint in their place; install or fix the engine to check them.',
        },
      ],
    });
  });

  it.each([
    ['named by a text', 'failed'],
    ['named by its arguments', { failurePrefix: 'failed', args: [] }],
  ])('writes a failed run under the failure prefix of an adapter %s', async (_form, adapter) => {
    const err: string[] = [];

    const code = await writeAdapterReport(adapter, () => Promise.reject(new Error('boom')), {
      stdout: { write: () => true },
      stderr: { write: (piece: string) => err.push(piece) },
    });

    expect([code, err]).toEqual([
      2,
      [
        `failed: boom. See ${textOf(troubleshootingUrl(TROUBLESHOOTING_ANCHORS.typescriptToolFails))}\n`,
      ],
    ]);
  });
});
