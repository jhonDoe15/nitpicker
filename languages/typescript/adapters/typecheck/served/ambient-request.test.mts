import { existsSync, writeFileSync } from 'node:fs';
import path from 'node:path';
import { describe, expect, it } from 'vitest';
import { useTemporaryProjects } from '../../../preset/test-support/temporary-projects.mts';
import { ambientRequest, withAmbientRequest } from './ambient-request.mts';

const { projectWith } = useTemporaryProjects('nitpicker-ambient-request-', {
  resolveSymlinks: true,
});

const AMBIENT = ['../types/a.d.ts'];

function source(files: readonly string[] | undefined, include: readonly string[] = ['types']) {
  const root = projectWith({
    '.git/HEAD': 'ref: refs/heads/main\n',
    'tsconfig.json': JSON.stringify({ include }),
    'types/a.d.ts': 'declare const A: string;\n',
    'app/config.json': JSON.stringify({ files }),
  });
  const reportedRoot = path.join(root, 'app');
  return {
    root,
    reportedRoot,
    configPath: path.join(reportedRoot, 'config.json'),
    environment: {},
  };
}

describe('the ambient files a type check names to the engine', () => {
  it.each([
    ['covers the package', ['types', 'app']],
    ['does not cover the package', ['types']],
  ])('come from the parent tsconfig that %s', (_name, include) => {
    const given = source(AMBIENT, include);

    const request = ambientRequest(given);

    expect(request?.files).toEqual([path.join(given.root, 'types/a.d.ts')]);
    expect(request?.folder).toBe(given.root);
    expect(path.dirname(request?.graph ?? '')).toBe(given.root);
    expect(path.dirname(request?.narrowed ?? '')).toBe(given.reportedRoot);
  });

  it.each([
    ['lists no files', undefined],
    ['lists only files of the package', ['./src/a.ts']],
  ])('are not named when the config %s', (_name, files) => {
    expect(ambientRequest(source(files))).toBeUndefined();
  });

  it('are not named when the caller reports the whole program', () => {
    expect(ambientRequest({ ...source(AMBIENT), reportedRoot: undefined })).toBeUndefined();
  });

  it('are not named without a parent tsconfig', () => {
    const { root, configPath, environment } = source(AMBIENT);

    expect(ambientRequest({ configPath, environment, reportedRoot: root })).toBeUndefined();
  });

  it('leave none of the configs that the engine wrote behind', async () => {
    const written: string[] = [];

    await expect(
      withAmbientRequest(source(AMBIENT), (request) => {
        written.push(request?.graph ?? '', request?.narrowed ?? '');
        for (const file of written) {
          writeFileSync(file, '{}');
        }
        return Promise.reject(new Error('stopped'));
      }),
    ).rejects.toThrow('stopped');

    expect(written.map((file) => existsSync(file))).toEqual([false, false]);
  });
});
