import { chmodSync, readFileSync, mkdtempSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import path from 'node:path';
import { afterAll, beforeAll, describe, expect, it } from 'vitest';
import { engineOutput, engineStepOutput, type ListedFile } from '../engine-files.mts';
import { UNANSWERED, withEngineNotices } from '../notices/notice-scope.mts';

const SCRIPT = [
  "const fs = require('node:fs');",
  'const [command, , list, , out] = process.argv.slice(2);',
  "if (command === 'fail') { process.stderr.write('boom\\n'); process.exit(4); }",
  "if (command !== 'unreadable') fs.writeFileSync(out, 'ok');",
].join('\n');
const STEP = { step: 'reuse', tool: 'reuse', label: 'Reuse', unchecked: 'The reuse checks' };
const FILES: readonly ListedFile[] = [{ path: '/a.ts', display: 'a.ts' }];
const NONE: readonly ListedFile[] = [];
const REQUIRED = 'NITPICKER_STRUCTURE_ENGINE';
const MISSING = path.join(tmpdir(), 'nitpicker-engine-files-missing', 'engine');

function readLength(out: string): number {
  return readFileSync(out, 'utf8').length;
}

function readEmptyOut(): number {
  throw new Error('cannot read');
}

describe.skipIf(process.platform === 'win32')('engine files', () => {
  const folder = mkdtempSync(path.join(tmpdir(), 'nitpicker-engine-files-'));
  const binary = path.join(folder, 'engine');

  beforeAll(() => {
    writeFileSync(binary, `#!${process.execPath}\n${SCRIPT}\n`);
    chmodSync(binary, 0o755);
  });

  afterAll(() => {
    rmSync(folder, { recursive: true, force: true });
  });

  it('gives what the engine wrote for the listed files, read as the caller asks', () => {
    expect(
      engineOutput('echo', { files: FILES, environment: { NITPICKER_ENGINE: binary } }, readLength),
    ).toBe(2);
  });

  it('gives nothing without files, with the engine off or missing, or when the engine fails', () => {
    const run = (
      files: readonly ListedFile[],
      environment: Record<string, string>,
      command = 'echo',
    ) => engineOutput(command, { files, environment }, readLength);

    expect([
      run(NONE, { NITPICKER_ENGINE: binary }),
      run(FILES, { NITPICKER_ENGINE: binary, [REQUIRED]: 'off' }),
      run(FILES, { NITPICKER_ENGINE: MISSING }),
      run(FILES, { NITPICKER_ENGINE: binary }, 'fail'),
      run(FILES, { NITPICKER_ENGINE: binary }, 'unreadable'),
    ]).toStrictEqual([undefined, undefined, undefined, undefined, undefined]);
  });

  it('throws for a missing engine when the structure engine is required', () => {
    expect(() =>
      engineOutput(
        'echo',
        { files: FILES, environment: { NITPICKER_ENGINE: MISSING, [REQUIRED]: 'required' } },
        readLength,
      ),
    ).toThrow(`${REQUIRED}=required, but there is no engine binary`);
    expect(() =>
      engineOutput(
        'echo',
        { files: FILES, environment: { NITPICKER_ENGINE: binary, [REQUIRED]: 'required' } },
        readEmptyOut,
      ),
    ).toThrow(`${REQUIRED}=required, but its output could not be read: Error: cannot read`);
  });

  it('answers a step with the output, and with nothing for no files', async () => {
    const { value } = await withEngineNotices(() =>
      Promise.resolve([
        engineStepOutput(
          'echo',
          { files: FILES, environment: { NITPICKER_ENGINE: binary }, step: STEP },
          readLength,
        ),
        engineStepOutput(
          'echo',
          { files: NONE, environment: { NITPICKER_ENGINE: binary }, step: STEP },
          readLength,
        ),
      ]),
    );
    expect(value).toStrictEqual([2, undefined]);
  });

  it('leaves a step unanswered with a notice when the engine is missing or fails', async () => {
    const { value, runNotes, failures } = await withEngineNotices(() =>
      Promise.resolve([
        engineStepOutput(
          'echo',
          { files: FILES, environment: { NITPICKER_ENGINE: MISSING }, step: STEP },
          readLength,
        ),
        engineStepOutput(
          'fail',
          { files: FILES, environment: { NITPICKER_ENGINE: binary }, step: STEP },
          readLength,
        ),
      ]),
    );
    expect([value, runNotes, failures.length]).toStrictEqual([[UNANSWERED, UNANSWERED], [], 1]);
  });

  it.each([
    [MISSING, 0, ['engine-unavailable']],
    ['off', 1, []],
  ])(
    'with NITPICKER_ENGINE=%s gives %i run notes and the errors %j',
    async (engine, notes, rules) => {
      const { runNotes, failures } = await withEngineNotices(() =>
        Promise.resolve(
          engineStepOutput(
            'echo',
            { files: FILES, environment: { NITPICKER_ENGINE: engine }, step: STEP },
            readLength,
          ),
        ),
      );
      expect([runNotes.length, failures.map(({ rule }) => rule)]).toStrictEqual([notes, rules]);
    },
  );
});
