import { chmodSync } from 'node:fs';
import path from 'node:path';
import { describe, expect, it } from 'vitest';
import { useTempProjects } from '../../../shared/test-support/temp-projects.mts';
import { executableSuffix, exitCodeOf, report, started, startedScript } from './probes.mts';

const projectWith = useTempProjects('nitpicker-probes-');
const EXECUTABLE_MODE = 0o755;

describe('the platform probes', () => {
  it('names the executable suffix of a platform', () => {
    expect([executableSuffix('win32'), executableSuffix('linux')]).toEqual(['.exe', '']);
  });

  it('exits with 1 unless every check passed', () => {
    expect([exitCodeOf([true, true]), exitCodeOf([true, false])]).toEqual([0, 1]);
  });

  it('reports a passing check and a check that throws an error or something else', () => {
    const written: string[] = [];
    const write = (text: string): void => {
      written.push(text);
    };
    const failing = (thrown: unknown) => () => {
      throw thrown;
    };

    expect([
      report({ name: 'one', run: () => 'fine' }, write),
      report({ name: 'two', run: failing(new Error('broken')) }, write),
      report({ name: 'three', run: failing('odd') }, write),
    ]).toEqual([true, false, false]);
    expect(written).toEqual(['one: fine\n', 'two: broken\n', 'three: odd\n']);
  });
});

describe.skipIf(process.platform === 'win32')('starting a tool', () => {
  it('starts an installed binary and names a missing or broken one', () => {
    const root = projectWith({
      'good.sh': '#!/bin/sh\nexit 0\n',
      'bad.sh': '#!/bin/sh\necho oops >&2\nexit 3\n',
    });
    chmodSync(path.join(root, 'good.sh'), EXECUTABLE_MODE);
    chmodSync(path.join(root, 'bad.sh'), EXECUTABLE_MODE);
    const good = path.join(root, 'good.sh');

    expect(started(good, 'good')).toBe(`started ${good}`);
    expect(() => started(path.join(root, 'bad.sh'), 'bad')).toThrow('bad cannot start: oops');
    expect(() => started(undefined, 'none')).toThrow('none is not installed');
  });

  it('starts a node script that answers --version and names one that does not', () => {
    const root = projectWith({
      'good.mjs': 'process.exit(0);\n',
      'bad.mjs': "process.stderr.write('no version\\nmore\\n');\nprocess.exit(2);\n",
    });

    expect(startedScript('good', path.join(root, 'good.mjs'))).toBe('started');
    expect(() => startedScript('bad', path.join(root, 'bad.mjs'))).toThrow(
      'bad cannot start: no version',
    );
  });
});
