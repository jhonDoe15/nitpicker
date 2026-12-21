import { chmodSync } from 'node:fs';
import path from 'node:path';
import { describe, expect, it } from 'vitest';
import { useTempProjects } from '../../../shared/test-support/temp-projects.mts';
import { spawnJscpd } from './spawn-jscpd.mts';

const projectWith = useTempProjects('nitpicker-spawn-jscpd-');
const EXECUTABLE_MODE = 0o755;

function request(binary: string, cwd: string, where?: string) {
  return {
    binary,
    args: ['--check'],
    cwd,
    name: 'jscpd',
    ...(where === undefined ? {} : { where }),
  };
}

describe.skipIf(process.platform === 'win32')('running jscpd', () => {
  it('returns when the binary exits cleanly', () => {
    const root = projectWith({ 'ok.sh': '#!/bin/sh\nexit 0\n' });
    chmodSync(path.join(root, 'ok.sh'), EXECUTABLE_MODE);

    expect(() => {
      spawnJscpd(request(path.join(root, 'ok.sh'), root));
    }).not.toThrow();
  });

  it('throws the start error of a binary that cannot start', () => {
    const root = projectWith({ keep: '' });

    expect(() => {
      spawnJscpd(request(path.join(root, 'missing'), root));
    }).toThrow('ENOENT');
  });

  it('names the failure, and where it happened when that is given', () => {
    const root = projectWith({ 'bad.sh': '#!/bin/sh\necho clones >&2\nexit 2\n' });
    chmodSync(path.join(root, 'bad.sh'), EXECUTABLE_MODE);
    const bad = path.join(root, 'bad.sh');

    expect(() => {
      spawnJscpd(request(bad, root));
    }).toThrow('jscpd exited with 2: clones');
    expect(() => {
      spawnJscpd(request(bad, root, 'src'));
    }).toThrow('jscpd exited with 2 in src: clones');
  });
});
