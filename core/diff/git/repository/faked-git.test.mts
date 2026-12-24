import { chmodSync, writeFileSync } from 'node:fs';
import path from 'node:path';
import { afterEach, describe, expect, it, vi } from 'vitest';
import { useTempProjects } from '../../../../shared/test-support/temp-projects.mts';
import { readRepositoryChanges } from '../patches/changes.mts';
import { readBlobTexts } from './blobs.mts';

const project = useTempProjects('nitpicker-faked-git-');

function fakeGit(script: string): string {
  const folder = project({ 'a.txt': '' });
  const file = path.join(folder, 'git');
  writeFileSync(file, `#!/bin/sh\n${script}\ncat > /dev/null\n`);
  chmodSync(file, 0o755);
  vi.stubEnv('PATH', `${folder}${path.delimiter}${String(process.env['PATH'])}`);
  return folder;
}

afterEach(() => {
  vi.unstubAllEnvs();
});

describe.runIf(process.platform !== 'win32')('output git cuts short', () => {
  it('gives the texts before the object that went missing', () => {
    const batch = String.raw`one blob 2\nhi\ntwo missing\n`;
    const root = fakeGit(
      `case "$2" in --batch) printf '${batch}';; *) printf 'blob 2\\nblob 2\\n';; esac`,
    );

    expect([...readBlobTexts(root, ['one', 'two'])]).toEqual([['one', 'hi']]);
  });

  it('is refused when a rename lacks its second path', () => {
    const root = fakeGit(String.raw`printf 'R100\0old.ts'`);

    expect(() =>
      readRepositoryChanges({ repositoryRoot: root, mergeBaseSha: 'a', headSha: 'b' }),
    ).toThrow('Malformed git rename output: missing changed path');
  });
});
