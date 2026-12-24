import { mkdtempSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import path from 'node:path';
import { afterAll, describe, expect, it } from 'vitest';
import { runCli } from '../../cli.mts';

const root = mkdtempSync(path.join(tmpdir(), 'nitpicker-startup-'));
writeFileSync(path.join(root, 'nitpicker.config.jsonc'), '{}');

afterAll(() => {
  rmSync(root, { recursive: true, force: true });
});

async function errorsOf(environment: NodeJS.ProcessEnv): Promise<string> {
  const lines: string[] = [];
  const exitCode = await runCli({
    arguments_: [],
    environment,
    workingDirectory: root,
    stdout: { write: () => true },
    stderr: { write: (line: string) => lines.push(line) > 0 },
  });
  expect(exitCode).toBe(2);
  return lines.join('');
}

describe('starting a run', () => {
  it('refuses an engine path that is not a file before looking at the project', async () => {
    const engine = path.join(root, 'none');
    const errors = await errorsOf({ ...process.env, NITPICKER_ENGINE: engine });

    expect(errors).toBe(
      `nitpicker failed: NITPICKER_ENGINE is "${engine}", which is not a file. Set it to the path of ` +
        'a nitpicker engine binary, to "off" to run without the engine, or unset it to use the packaged one.\n',
    );
  });
});
