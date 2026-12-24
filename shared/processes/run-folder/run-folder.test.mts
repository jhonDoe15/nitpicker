import { existsSync, mkdtempSync } from 'node:fs';
import { tmpdir } from 'node:os';
import path from 'node:path';
import { describe, expect, it } from 'vitest';
import { withSharedBuildDirectory } from '../../../core/tooling/build-once/build-once.mts';
import { SHARED_BUILD_DIRECTORY_ENVIRONMENT, runTemporaryFolder } from './run-folder.mts';

describe('the folder an analyzer makes its temporary folders in', () => {
  it('goes away with the run, whatever the analyzer left in it', async () => {
    const left = await withSharedBuildDirectory((environment) =>
      Promise.resolve(mkdtempSync(path.join(runTemporaryFolder(environment), 'left-'))),
    );

    expect(path.dirname(path.dirname(left))).toBe(path.resolve(tmpdir()));
    expect(existsSync(left)).toBe(false);
  });

  it.each([
    ['outside a run', {}],
    ['with an empty setting', { [SHARED_BUILD_DIRECTORY_ENVIRONMENT]: '' }],
    [
      'once the run has ended',
      { [SHARED_BUILD_DIRECTORY_ENVIRONMENT]: path.join(tmpdir(), 'nitpicker-shared-ended') },
    ],
  ])("is the system's folder %s", (_case, environment) => {
    expect(runTemporaryFolder(environment)).toBe(tmpdir());
  });
});
