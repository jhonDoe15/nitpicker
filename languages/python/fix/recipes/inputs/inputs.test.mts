import path from 'node:path';
import { afterEach, describe, expect, it } from 'vitest';
import { createScratch } from '../../../adapters/test-support/scratch.mts';
import type { NitpickerConfig } from '../../../../../shared/values/config-types.mts';
import { withPythonFixContext } from '../../python-fix-session.mts';
import type { ToolContext } from '../../../adapters/typed/context/tool-context-types.mts';
import { commentedCodeInputs } from './commented-code-inputs.mts';
import { installedVersions } from './dependency-inputs.mts';
import { unusedIgnoreInputs } from './unused-ignore-inputs.mts';

const scratch = createScratch();

afterEach(scratch.cleanup);

type Invocation = { command: string; args: readonly string[] };

function inContext<Result>(
  { config, reply }: { config?: NitpickerConfig; reply: (call: Invocation) => string },
  use: (context: ToolContext) => Result,
): Result {
  const root = scratch.write(scratch.directory(), { 'a.py': 'x = 1\ny = 2\n' });
  return withPythonFixContext(
    {
      projectRoot: root,
      config: config ?? {},
      headPolicy: {},
      executeFixCommand: (call) => ({ status: 0, stdout: reply(call), stderr: '' }),
    },
    use,
  );
}

describe('commented code inputs', () => {
  it('keeps only ERA001 reports of the files asked for', () => {
    const recorded = inContext(
      {
        reply: ({ args }) =>
          args.includes('json')
            ? JSON.stringify(
                [
                  ['ERA001', 'a.py'],
                  ['F401', 'a.py'],
                  ['ERA001', 'other.py'],
                ].map(([code, file]) => ({
                  code,
                  filename: path.join(String(args.at(-1)), '..', String(file)),
                  location: { row: 2 },
                })),
              )
            : '',
      },
      (context) => commentedCodeInputs(context, [{ path: 'a.py' }]),
    );

    expect(recorded).toEqual({});
  });
});

describe('installed versions', () => {
  it('asks for nothing when no finding is unlisted', () => {
    const versions = inContext({ reply: () => '' }, (context) =>
      installedVersions(context, [{ identity: 'unused:x' }]),
    );

    expect(versions).toEqual({});
  });
});

describe('unused ignore inputs', () => {
  it('reads nothing for a project that does not use mypy', () => {
    const found = inContext(
      { config: { python: { typeChecker: 'pyright' } }, reply: () => '' },
      (context) => unusedIgnoreInputs(context, [{ path: 'a.py' }]),
    );

    expect(found).toEqual({});
  });

  it('groups the unused ignores of mypy by the file they are in', () => {
    const found = inContext(
      {
        config: { python: { typeChecker: 'mypy' } },
        reply: () =>
          [
            'a.py:1: error: Unused "type: ignore" comment  [unused-ignore]',
            'a.py:2: error: Unused "type: ignore" comment  [unused-ignore]',
            'a.py:2: error: Missing return  [return]',
            'b.py:1: error: Unused "type: ignore" comment  [unused-ignore]',
          ].join('\n'),
      },
      (context) => unusedIgnoreInputs(context, [{ path: 'a.py' }]),
    );

    const message = 'Unused "type: ignore" comment';
    expect(found).toEqual({
      'a.py': {
        text: 'x = 1\ny = 2\n',
        ignores: [
          { line: 1, message },
          { line: 2, message },
        ],
      },
    });
  });
});
