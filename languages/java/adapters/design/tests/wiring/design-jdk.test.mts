import type { SpawnSyncReturns } from 'node:child_process';
import { mkdirSync, mkdtempSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import path from 'node:path';
import { afterEach, describe, expect, it } from 'vitest';
import { javaCommand } from '../../../../maven/programs/java-command.mts';
import { PATTERN_SWITCH_JDK, toolJava } from '../../producer/design-jdk.mts';
import { compileDesignProgram } from '../../producer/design-program.mts';

const PARSER = '/jdks/jdk17/bin/java';
const NEEDED = `DesignFacts needs a JDK ${String(PATTERN_SWITCH_JDK)} or newer with a javac to compile and run`;
const work: string[] = [];

function folder(): string {
  const root = mkdtempSync(path.join(tmpdir(), 'nitpicker-design-jdk-'));
  work.push(root);
  return root;
}

function installedJava(root: string): string {
  mkdirSync(path.join(root, 'bin'), { recursive: true });
  writeFileSync(path.join(root, 'bin', 'java'), '');
  return path.join(root, 'bin', 'java');
}

function probing(
  featureOf: (java: string) => number | undefined,
  javacMissing: (javac: string) => boolean = () => false,
) {
  const probed: string[] = [];
  function spawn(command: string): SpawnSyncReturns<string> {
    probed.push(command);
    const javac = command.endsWith('javac');
    const feature = featureOf(javac ? command.replace(/javac$/u, 'java') : command);
    if (feature === undefined || (javac && javacMissing(command))) {
      return {
        pid: 0,
        output: [],
        signal: null,
        status: null,
        stdout: '',
        stderr: '',
        error: new Error(`spawn ${command} ENOENT`),
      };
    }
    return {
      pid: 0,
      output: [],
      signal: null,
      status: 0,
      stdout: '',
      stderr: javac ? `javac ${String(feature)}.0.1` : `openjdk version "${String(feature)}.0.1"`,
    };
  }
  return { probed, spawn };
}

afterEach(() => {
  for (const root of work.splice(0)) {
    rmSync(root, { recursive: true, force: true });
  }
});

describe('the JDK that runs the design facts program', () => {
  it('runs on the build parser JDK when it is 21 or newer, with its javac', () => {
    const { probed, spawn } = probing(() => 25);

    expect(toolJava({ java: PARSER, spawn })).toBe(PARSER);
    expect(probed).toEqual([PARSER, '/jdks/jdk17/bin/javac']);
  });

  it('runs on the default java when the parser JDK is older, before any installed JDK', () => {
    const defaultJava = javaCommand('java');
    const { spawn } = probing((java) =>
      java === defaultJava ? 25 : java === PARSER ? 17 : PATTERN_SWITCH_JDK,
    );

    expect(toolJava({ java: PARSER, spawn })).toBe(defaultJava);
    expect(toolJava({ java: '', spawn })).toBe(defaultJava);
  });

  it('runs on the lowest installed JDK 21 or newer when the others are older', () => {
    const installed = installedJava(folder());
    const { spawn } = probing((java) => (java === installed ? PATTERN_SWITCH_JDK : 17));

    expect(
      toolJava({
        java: PARSER,
        environment: { JAVA_HOME_21_X64: path.dirname(path.dirname(installed)) },
        spawn,
      }),
    ).toBe(installed);
  });

  it('skips a JDK 21 that has no javac, such as a JRE', () => {
    const installed = installedJava(folder());
    const jreJavac = path.join(path.dirname(installed), 'javac');
    const { spawn } = probing(
      (java) => (java === installed ? PATTERN_SWITCH_JDK : 17),
      (javac) => javac === jreJavac,
    );

    expect(() =>
      toolJava({
        java: PARSER,
        environment: { JAVA_HOME_21_X64: path.dirname(path.dirname(installed)) },
        spawn,
      }),
    ).toThrow(`${NEEDED}, and /jdks/jdk17/bin/java is JDK 17.`);
  });

  it('names the JDK it needs when no JDK 21 or newer is found', () => {
    const { spawn } = probing(() => 17);

    expect(() => toolJava({ java: PARSER, spawn })).toThrow(
      `${NEEDED}, and /jdks/jdk17/bin/java is JDK 17.`,
    );
  });

  it('says the parser java reports no version when it cannot be run', () => {
    const { spawn } = probing(() => undefined);

    expect(() => toolJava({ java: '/jdks/broken/bin/java', spawn })).toThrow(
      `${NEEDED}, and /jdks/broken/bin/java reports no version.`,
    );
  });

  it('compiles with the javac beside the JDK the program runs on', () => {
    const { probed, spawn } = probing(() => PATTERN_SWITCH_JDK);

    compileDesignProgram({ sources: [], cache: folder(), spawn, java: '/jdks/jdk21/bin/java' });

    expect(probed).toEqual([
      '/jdks/jdk21/bin/javac',
      '/jdks/jdk21/bin/java',
      '/jdks/jdk21/bin/javac',
    ]);
  });
});
