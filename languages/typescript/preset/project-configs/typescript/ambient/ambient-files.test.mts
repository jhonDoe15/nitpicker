import { readdirSync, rmSync, writeFileSync } from 'node:fs';
import path from 'node:path';
import { describe, expect, it } from 'vitest';
import { AMBIENT_FILES_VARIABLE } from '../../../../../../shared/engine/ambient-files/ambient-files-folder.mts';
import { useTemporaryProjects } from '../../../test-support/temporary-projects.mts';
import { ambientFilesOf } from './ambient-files.mts';

const { projectWith } = useTemporaryProjects('nitpicker-ambient-files-', { resolveSymlinks: true });

function repository(): { readonly root: string; readonly tsconfig: string } {
  const root = projectWith({
    'tsconfig.json': JSON.stringify({ include: ['types', 'app'] }),
    'types/script.d.ts': 'declare const VERSION: string;\n',
    'types/block.d.ts': "declare module 'x' {}\nexport {};\n",
    'types/plain.d.ts': 'export interface Plain {}\n',
    'app/setup.ts': 'declare global {\n  var mock: number;\n}\nexport {};\n',
    'app/main.ts': 'export const main = 1;\n',
  });
  return { root, tsconfig: path.join(root, 'tsconfig.json') };
}

function names(root: string, files: readonly string[]): string[] {
  return files.map((file) => path.relative(root, file).replaceAll('\\', '/')).toSorted();
}

const AMBIENT = ['app/setup.ts', 'types/block.d.ts', 'types/script.d.ts'];

describe('the ambient files of a parent tsconfig', () => {
  it('are the files that declare something without being imported', () => {
    const { root, tsconfig } = repository();

    expect(names(root, ambientFilesOf(tsconfig))).toEqual(AMBIENT);
  });

  it('are looked for once per run and kept in the folder of the run', () => {
    const { root, tsconfig } = repository();
    const environment = { [AMBIENT_FILES_VARIABLE]: path.join(root, 'run') };

    const first = ambientFilesOf(tsconfig, environment);
    rmSync(path.join(root, 'types'), { recursive: true });

    expect(names(root, first)).toEqual(AMBIENT);
    expect(ambientFilesOf(tsconfig, environment)).toEqual(first);
  });

  it('are looked for again when the tsconfig changed', () => {
    const { root, tsconfig } = repository();
    const environment = { [AMBIENT_FILES_VARIABLE]: path.join(root, 'run') };

    ambientFilesOf(tsconfig, environment);
    writeFileSync(tsconfig, JSON.stringify({ include: ['app'] }));

    expect(names(root, ambientFilesOf(tsconfig, environment))).toEqual(['app/setup.ts']);
  });

  it.each(['{ not json', '{"files": 1}', '[1]'])(
    'are looked for again when the kept list reads %s',
    (text) => {
      const { root, tsconfig } = repository();
      const run = path.join(root, 'run');
      const environment = { [AMBIENT_FILES_VARIABLE]: run };

      ambientFilesOf(tsconfig, environment);
      for (const list of readdirSync(run)) {
        writeFileSync(path.join(run, list), text);
      }

      expect(names(root, ambientFilesOf(tsconfig, environment))).toEqual(AMBIENT);
    },
  );

  it('do not need the folder of the run to be writable', () => {
    const { root, tsconfig } = repository();
    const environment = { [AMBIENT_FILES_VARIABLE]: path.join(tsconfig, 'run') };

    expect(names(root, ambientFilesOf(tsconfig, environment))).toEqual(AMBIENT);
  });
});
