import { describe, expect, it } from 'vitest';
import { runCli as nitpickerCli } from '../../../cli.mts';
import { usePythonFixtures } from '../test-support/python-cli-harness.mts';
import {
  FOLLOWED_CHECKS,
  conventionsChange,
  formatterChecks,
} from '../test-support/formatter-conventions.mts';
import { loadLanguages } from '../../../languages/language-table.mts';

await loadLanguages(['python']);

const { callsLog, pythonRepository, run } = usePythonFixtures(nitpickerCli);

describe('nitpicker with "preset": "python" running the analyzers as child processes', () => {
  it('passes the followed conventions to the formatter', async () => {
    const calls = callsLog();
    const root = conventionsChange(pythonRepository);

    const result = await run(root, [], { subprocess: true });

    expect(result.exitCode, result.text).toBe(0);
    expect(formatterChecks(calls())).toEqual(FOLLOWED_CHECKS);
  });
});
