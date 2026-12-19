import { describe, expect, it } from 'vitest';
import { runCli as nitpickerCli } from '../cli.mts';
import { fakeAnalyzer, useCliFixtures } from '../command/test-support/cli-harness.mts';
import type { FileMap } from '../diff/git/test-support/fixture-files.mts';
import { policy } from '../diff/execution/test-support/analyzer-findings.mts';
import { captureOutput } from '../diff/reporting/test-support/output-capture.mts';

const { createRepository, makeOutputRoot, runCli } = useCliFixtures(nitpickerCli);
const HINT_START =
  'nitpicker: no "preset" is set, so the TypeScript preset runs, but these sources';

async function stderrOf(files: FileMap) {
  const repository = createRepository({ 'quality-policy.json': policy(), ...files });
  const output = captureOutput();
  await runCli({
    arguments_: ['--base', repository.baseRef, '--output', makeOutputRoot()],
    environment: {},
    currentProjectRoot: repository.root,
    analyzers: [fakeAnalyzer()],
    stdout: output.stdout,
    stderr: output.stderr,
  });
  return output.stderrText;
}

describe('a run without a preset', () => {
  it('hints at the javascript preset on stderr for a JavaScript project', async () => {
    expect(await stderrOf({ 'src/main/clean.js': 'export const clean = true;\n' })).toBe(
      `${HINT_START} are JavaScript (no TypeScript files or tsconfig.json). Add "preset": "javascript" to nitpicker.config.json, or run \`nitpicker init\`.\n`,
    );
  });

  it('says nothing for a TypeScript project', async () => {
    expect(await stderrOf({ 'src/main/clean.ts': 'export const clean = true;\n' })).toBe('');
  });

  it('says nothing once the preset is declared', async () => {
    const files = {
      'nitpicker.config.json': '{ "preset": "javascript" }\n',
      'src/main/clean.js': 'export const clean = true;\n',
    };

    expect(await stderrOf(files)).toBe('');
  });
});
