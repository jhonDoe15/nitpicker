import { readFileSync, writeFileSync } from 'node:fs';
import { describe, expect, it } from 'vitest';
import { modelDepth } from '../../producer/model-depth.mts';

const FILES = ['src/main/java/shop/Shop.java'];
const ROW = { package: 'shop', file: FILES[0], shallow: true };
const ENGINE = { NITPICKER_ENGINE: process.execPath };

function out(argumentList: readonly string[]): string {
  return argumentList[argumentList.indexOf('--out') + 1] ?? '';
}

describe('the code model depth rows of the Java design facts', () => {
  it('asks the engine for the model of the listed files and keeps its depth rows', () => {
    const calls: string[][] = [];
    const rows = modelDepth(
      { projectRoot: '/project', files: FILES, environment: ENGINE },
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

  it('gives no rows when the engine is off or there are no files', () => {
    const run = () => {
      throw new Error('the engine must not start');
    };
    const off = { NITPICKER_ENGINE: 'off' };

    expect(
      modelDepth({ projectRoot: '/project', files: FILES, environment: off }, { run }),
    ).toEqual([]);
    expect(
      modelDepth({ projectRoot: '/project', files: [], environment: ENGINE }, { run }),
    ).toEqual([]);
  });

  it('gives no rows, and leaves the other design rules running, when the engine stops', () => {
    const run = () => ({ status: 101, stdout: '', stderr: 'panicked' });

    expect(
      modelDepth({ projectRoot: '/project', files: FILES, environment: ENGINE }, { run }),
    ).toEqual([]);
  });

  it('hands the engine normalized paths, as the design program writes them', () => {
    const listed: string[] = [];
    modelDepth(
      { projectRoot: '/project', files: ['./src/main/java//shop/Shop.java'], environment: ENGINE },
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
