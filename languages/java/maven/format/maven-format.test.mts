import { chmodSync, readFileSync } from 'node:fs';
import path from 'node:path';
import { afterEach, describe, expect, it, vi } from 'vitest';
import { useTempProjects } from '../../../../shared/test-support/temp-projects.mts';
import { FORMAT_ERRORS } from '../../adapters/reporting/format-findings.mts';
import { FORMAT_FILES } from '../../adapters/reporting/skips/refuted-formatter.mts';
import { fakeFormatEngine } from '../../builds/format/test-support/fake-format-engine.mts';
import { runFormat } from './maven-format.mts';

const projectWith = useTempProjects('nitpicker-maven-format-engine-');

afterEach(() => {
  vi.unstubAllEnvs();
});

function formatted(sources: readonly string[], run: string) {
  const root = projectWith({
    'report/.keep': '',
    'jdk/bin/java': `#!/bin/sh\n[ "$1" = -version ] && echo 'openjdk version "21.0.1"' >&2 && exit 0\n${run}\n`,
    ...Object.fromEntries(sources.map((name) => [`src/${name}`, 'class A {}\n'])),
  });
  chmodSync(path.join(root, 'jdk/bin/java'), 0o755);
  vi.stubEnv('JAVA_HOME', path.join(root, 'jdk'));
  const reportDir = path.join(root, 'report');
  runFormat({
    module: { basedir: root, sourceRoots: [path.join(root, 'src')], testSourceRoots: [] },
    reportDir,
    tools: { format: ['google.jar'] },
    environment: fakeFormatEngine(root),
    javaStyle: 'google',
    formatterVersion: '1.35.0',
  });
  function report(name: string) {
    return readFileSync(path.join(reportDir, name), 'utf8').replaceAll(`${root}/src/`, '');
  }
  return { report };
}

describe('runFormat with the engine', () => {
  it('joins what the engine and the formatter found, and hands on only the files left', () => {
    const { report } = formatted(
      ['A.java', 'BLeft.java'],
      String.raw`grep -o '/[^"=]*/[A-Z][A-Za-z]*\.java' "${'$'}{1#@}"`,
    );

    expect(report('format.txt')).toBe('A.java\nBLeft.java\n');
    expect(report(FORMAT_FILES)).toBe('2');
  });

  it('starts no formatter when the engine answers for every file', () => {
    const { report } = formatted(['A.java', 'B.java'], 'echo started; exit 3');

    expect(report('format.txt')).toBe('A.java\nB.java\n');
    expect(report(FORMAT_ERRORS)).toBe('');
  });

  it('keeps the files that the formatter could not read beside what the engine found', () => {
    const { report } = formatted(
      ['A.java', 'BLeft.java'],
      'echo "$PWD/src/BLeft.java:2:1: error: bad" >&2; exit 1',
    );

    expect(report('format.txt')).toBe('A.java\n');
    expect(report(FORMAT_ERRORS)).toBe('BLeft.java:2:1: error: bad');
  });

  it('fails when the formatter fails on a file that the engine left without naming it', () => {
    expect(() => formatted(['BLeft.java'], 'echo broken >&2; exit 1')).toThrow('broken');
  });
});
