import { describe, expect, it } from 'vitest';
import { hostedRun } from './hosted-hygiene.mts';

describe('the hygiene check on an analyzer host', () => {
  it('fails with its message and leaves the host running', () => {
    const said: string[] = [];
    const sink = { write: (text: string) => said.push(text) };

    const status = hostedRun(['--check', 'unknown'], { stdout: sink, stderr: sink }, {});

    expect(status).toBe(2);
    expect(said).toEqual([
      expect.stringMatching(/^Hygiene check failed: [\s\S]*Unknown hygiene check[\s\S]*$/u),
    ]);
  });
});
