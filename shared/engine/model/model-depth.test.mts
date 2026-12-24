import { readFileSync, writeFileSync } from 'node:fs';
import { describe, expect, it } from 'vitest';
import { withEngineNoticesSync } from '../notices/notice-scope.mts';
import { modelDepth } from './model-depth.mts';

const FILES = ['src/main/java/shop/Shop.java'];
const ROW = { package: 'shop', file: FILES[0], shallow: true };
const ENGINE = { NITPICKER_ENGINE: process.execPath };

function out(argumentList: readonly string[]): string {
  return argumentList[argumentList.indexOf('--out') + 1] ?? '';
}

describe('the code model depth rows of the design facts', () => {
  it('asks the engine for the model of the listed files and keeps its depth rows', () => {
    const calls: string[][] = [];
    const rows = modelDepth(
      { language: 'java', projectRoot: '/project', files: FILES, environment: ENGINE },
      {
        run: (argumentList) => {
          calls.push([...argumentList]);
          writeFileSync(out(argumentList), JSON.stringify({ units: [], depth: [ROW] }));
          return { status: 0, stdout: '', stderr: '' };
        },
      },
    );

    expect(rows).toEqual([ROW]);
    expect(calls[0]?.slice(0, 3)).toEqual(['context', '--language', 'java']);
    expect(calls[0]?.slice(5, 7)).toEqual(['--project', '/project']);
  });

  it('says why the rule did not run when the engine is off or its call ends without facts', () => {
    const request = { language: 'java', projectRoot: '/project', files: FILES } as const;
    const off = withEngineNoticesSync(() =>
      modelDepth({ ...request, environment: { NITPICKER_ENGINE: 'off' } }),
    );
    const failed = withEngineNoticesSync(() =>
      modelDepth(
        { ...request, environment: ENGINE },
        { run: () => ({ status: 101, stdout: '', stderr: 'panicked' }) },
      ),
    );
    const silent = withEngineNoticesSync(() =>
      modelDepth({ ...request, files: [], environment: { NITPICKER_ENGINE: 'off' } }),
    );

    expect(off.runNotes.map(({ message }) => message)).toEqual([
      expect.stringMatching(/^The shallow-module rule did not run: the engine is off/u),
    ]);
    expect(off.failures).toEqual([]);
    expect(failed.failures.map(({ message }) => message)).toEqual([
      expect.stringMatching(
        /^The shallow-module rule did not run: the engine failed: context ended with status 101: panicked\./u,
      ),
    ]);
    expect([...silent.runNotes, ...silent.failures]).toEqual([]);
  });

  it('gives no rows when the engine is off or there are no files', () => {
    const run = () => {
      throw new Error('the engine must not start');
    };
    const off = { NITPICKER_ENGINE: 'off' };

    expect(
      modelDepth(
        { language: 'java', projectRoot: '/project', files: FILES, environment: off },
        { run },
      ),
    ).toEqual([]);
    expect(
      modelDepth(
        { language: 'java', projectRoot: '/project', files: [], environment: ENGINE },
        { run },
      ),
    ).toEqual([]);
  });

  it('gives no rows, and leaves the other design rules running, when the engine stops', () => {
    const run = () => ({ status: 101, stdout: '', stderr: 'panicked' });

    expect(
      modelDepth(
        { language: 'java', projectRoot: '/project', files: FILES, environment: ENGINE },
        { run },
      ),
    ).toEqual([]);
  });

  it('tells the engine which packages publish their entries', () => {
    const packages = [{ name: 'shop', dir: '', entries: ['src/index.ts'], unmapped: false }];
    let listed: unknown;
    modelDepth(
      {
        language: 'typescript',
        projectRoot: '/project',
        files: FILES,
        packages,
        environment: ENGINE,
      },
      {
        run: (argumentList) => {
          const file = argumentList[argumentList.indexOf('--packages') + 1] ?? '';
          listed = JSON.parse(readFileSync(file, 'utf8'));
          return { status: 1, stdout: '', stderr: '' };
        },
      },
    );

    expect(listed).toEqual(packages);
  });

  it('hands the engine normalized paths, as the design program writes them', () => {
    const listed: string[] = [];
    modelDepth(
      {
        language: 'java',
        projectRoot: '/project',
        files: ['./src/main/java//shop/Shop.java'],
        environment: ENGINE,
      },
      {
        run: (argumentList) => {
          const list = argumentList[argumentList.indexOf('--files') + 1] ?? '';
          listed.push(
            ...readFileSync(list, 'utf8')
              .split('\n')
              .filter((line) => line !== ''),
          );
          return { status: 1, stdout: '', stderr: '' };
        },
      },
    );

    expect(listed).toEqual(['src/main/java/shop/Shop.java']);
  });
});
