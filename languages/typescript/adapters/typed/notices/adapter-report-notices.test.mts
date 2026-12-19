import { describe, expect, it } from 'vitest';
import {
  noteFailedEngine,
  noteMissingEngine,
} from '../../../../../shared/engine/notices/notice-scope.mts';
import { writeAdapterReport } from '../static-checks.mts';

const LINT = { step: 'lint', tool: 'eslint', label: 'ESLint', unchecked: 'The lint rules' };
const STANDARDS = { step: 'standards', tool: 'standards', label: 'ESLint', unchecked: 'The standards' };

async function written(report: () => void): Promise<{ readonly code: number; readonly out: unknown }> {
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
    const { code, out } = await written(() => noteMissingEngine(STANDARDS));

    expect(code).toBe(0);
    expect(out).toMatchObject({
      findings: [],
      runNotes: [{ tool: 'standards', message: expect.stringMatching(/^The standards did not run: /u) }],
    });
  });

  it('turns a failed engine into a tool error', async () => {
    const { out } = await written(() =>
      noteFailedEngine(LINT, 'typescript-lint', { status: 1, stderr: '' }),
    );

    expect(out).toMatchObject({
      findings: [{ tool: 'eslint', rule: 'engine-unavailable', classification: 'tool-error' }],
    });
    expect(out).not.toHaveProperty('runNotes');
  });

  it('adds nothing when the engine answered', async () => {
    expect((await written(() => undefined)).out).toEqual({ findings: [] });
  });
});
