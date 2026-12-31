import { mkdirSync, readFileSync, writeFileSync } from 'node:fs';
import path from 'node:path';
import { describe, expect, it } from 'vitest';
import type { EngineStart } from '../../../../shared/engine/engine-run.mts';
import { NO_ENGINE_REASON } from '../../../../shared/engine/notices/engine-notices.mts';
import { useTempProjects } from '../../../../shared/test-support/temp-projects.mts';
import { readPinnedTools } from '../../catalog/java-build.mts';
import { formatterVersion } from '../../adapters/style/jvm-formatters.mts';
import {
  type JavaFormatPlan,
  javaFormatOnEngine,
  writeJavaFormatAnswer,
} from './format-engine.mts';

const projectWith = useTempProjects('nitpicker-java-format-engine-');
const FILES = ['/p/A.java', '/p/B.java', '/p/C.java'];
const LEFT_TO_FORMATTER = { unformatted: [], left: FILES };

function setup(release?: string) {
  const root = projectWith({ 'nitpicker-engine': '', 'jdk/bin/java': '' });
  if (release !== undefined) {
    writeFileSync(path.join(root, 'jdk/release'), release);
  }
  const plan: JavaFormatPlan = {
    style: 'google',
    version: '1.35.0',
    flags: [],
    java: path.join(root, 'jdk/bin/java'),
    files: FILES,
    task: 'check',
  };
  const calls: (readonly string[])[] = [];
  const answering: EngineStart = (argumentList) => {
    const at = (flag: string) => String(argumentList[argumentList.indexOf(flag) + 1]);
    calls.push(argumentList.filter((argument) => !argument.startsWith(path.dirname(at('--out')))));
    expect(readFileSync(at('--files'), 'utf8')).toBe('/p/A.java\n/p/B.java\n/p/C.java\n');
    writeFileSync(at('--out'), '/p/A.java\n');
    writeFileSync(at('--left'), '/p/C.java\n');
    return { status: 0, stdout: '', stderr: '' };
  };
  const environment = { NITPICKER_ENGINE: path.join(root, 'nitpicker-engine') };
  return { root, plan, calls, answering, environment };
}

function logged() {
  const written: string[] = [];
  return { written, log: { write: (text: string) => written.push(text) } };
}

describe('javaFormatOnEngine', () => {
  it('gives the files that are not formatted, and those that the formatter has to judge', () => {
    const { plan, calls, answering, environment } = setup('JAVA_VERSION="25.0.1"\n');

    expect(javaFormatOnEngine(plan, environment, { run: answering })).toEqual({
      unformatted: ['/p/A.java'],
      left: ['/p/C.java'],
    });
    expect(calls).toEqual([
      [
        'java-format',
        ...['--files', '--out', '--left', '--formatter-version', '1.35.0'],
        ...['--formatter-jdk', '25'],
      ],
    ]);
  });

  it('passes the flags of the style and the project, and names no JDK it cannot tell', () => {
    const { plan, calls, answering, environment } = setup();
    const flags = ['--skip-javadoc-formatting'];
    javaFormatOnEngine({ ...plan, style: 'aosp', flags, task: 'replace' }, environment, {
      run: answering,
    });

    expect(calls).toEqual([
      [
        'java-format',
        ...['--files', '--out', '--left', '--formatter-version', '1.35.0'],
        ...['--aosp', ...flags, '--replace'],
      ],
    ]);
  });

  it.each([
    ['google', []],
    ['aosp', ['--aosp']],
    ['palantir', ['--palantir']],
  ])('knows the version that nitpicker pins for the style %s', (style, flags) => {
    const { plan, calls, answering, environment } = setup();
    const version = formatterVersion(style, readPinnedTools(), undefined);
    javaFormatOnEngine({ ...plan, style, version }, environment, { run: answering });

    expect(calls).toEqual([
      [
        'java-format',
        ...['--files', '--out', '--left', '--formatter-version', String(version)],
        ...flags,
      ],
    ]);
  });

  it.each(['2.89.0', '2.98.0', '2.99.0', '2.103.0'])('names the palantir release %s', (version) => {
    const { plan, calls, answering, environment } = setup();
    javaFormatOnEngine({ ...plan, style: 'palantir', version }, environment, { run: answering });

    expect(calls).toEqual([
      [
        'java-format',
        ...['--files', '--out', '--left', '--formatter-version', version, '--palantir'],
      ],
    ]);
  });

  it.each([
    ['another formatter', { style: 'spring' }],
    ['a version that formats in another way', { version: '1.36.0' }],
    ['a palantir version that formats in another way', { style: 'palantir', version: '2.88.0' }],
    ['an unknown version', { version: undefined }],
    ['a file name that a list cannot hold', { files: ['/p/A\nB.java'] }],
  ])('does not call the engine for %s', (_, change) => {
    const { plan, calls, answering, environment } = setup();
    const wanted = { ...plan, ...change };

    expect(javaFormatOnEngine(wanted, environment, { run: answering })).toEqual({
      unformatted: [],
      left: wanted.files,
    });
    expect(calls).toEqual([]);
  });

  it('does not call the engine for a formatter on a JDK that reads less Java', () => {
    const { plan, calls, answering, environment } = setup('JAVA_VERSION="17.0.9"\n');

    expect(javaFormatOnEngine(plan, environment, { run: answering })).toEqual(LEFT_TO_FORMATTER);
    expect(calls).toEqual([]);
  });
});

describe('javaFormatOnEngine without an answer', () => {
  it('leaves every file to the formatter, and says why, when the engine is off', () => {
    const { plan } = setup();
    const { written, log } = logged();

    expect(javaFormatOnEngine(plan, { NITPICKER_ENGINE: 'off' }, { log })).toEqual({
      ...LEFT_TO_FORMATTER,
      reason: NO_ENGINE_REASON,
    });
    expect(written.join('')).toContain(NO_ENGINE_REASON);
  });

  it.each([
    ['unknown command java-format\n', 'unknown command java-format'],
    ['', 'exit status 2'],
  ])('leaves every file to the formatter when the engine fails saying "%s"', (stderr, reason) => {
    const { plan, environment } = setup();
    const { written, log } = logged();
    const run: EngineStart = (argumentList) => {
      writeFileSync(String(argumentList[argumentList.indexOf('--out') + 1]), '/p/A.java\n');
      return { status: 2, stdout: '', stderr };
    };

    expect(javaFormatOnEngine(plan, environment, { run, log })).toEqual({
      ...LEFT_TO_FORMATTER,
      reason,
    });
    expect(written).toEqual([
      `nitpicker: the engine did not check the Java format, google-java-format does: ${reason}\n`,
    ]);
  });

  it('names palantir-java-format where that is the formatter', () => {
    const { plan } = setup();
    const { written, log } = logged();
    javaFormatOnEngine(
      { ...plan, style: 'palantir', version: '2.90.0' },
      { NITPICKER_ENGINE: 'off' },
      { log },
    );

    expect(written).toEqual([
      `nitpicker: the engine did not check the Java format, palantir-java-format does: ${NO_ENGINE_REASON}\n`,
    ]);
  });

  it('leaves every file to the formatter when the engine writes no lists', () => {
    const { plan, environment } = setup();
    const run: EngineStart = () => ({ status: 0, stdout: '', stderr: '' });
    const { reason, ...lists } = javaFormatOnEngine(plan, environment, { run });

    expect(lists).toEqual(LEFT_TO_FORMATTER);
    expect(reason?.replace(/'.*'/u, 'the list')).toBe(
      'ENOENT: no such file or directory, open the list',
    );
  });
});

describe('writeJavaFormatAnswer', () => {
  it('writes the answer that the Gradle task reads', () => {
    const { root, plan, calls, answering, environment } = setup();
    const answer = path.join(root, 'work/answer.json');
    mkdirSync(path.dirname(answer));
    const palantir = { ...plan, style: 'palantir', version: '2.99.0', answer };
    writeJavaFormatAnswer(palantir, environment, { run: answering });

    expect(JSON.parse(readFileSync(answer, 'utf8'))).toEqual({
      unformatted: ['/p/A.java'],
      left: ['/p/C.java'],
    });
    expect(calls).toEqual([
      [
        'java-format',
        ...['--files', '--out', '--left', '--formatter-version', '2.99.0', '--palantir'],
      ],
    ]);
  });
});
