import type { SpawnResult } from '../adapters/typed/java-values.mts';
import { chmodSync, mkdtempSync, realpathSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import path from 'node:path';
import { afterEach, describe, expect, it, vi } from 'vitest';
import { analyzeJavaSnapshot, MAVEN_FAILURE_RULE } from '../adapters/java-runner.mts';
import { onlyPlainOptions } from '../builds/host/client/host-client.mts';
import {
  mavenErrorSummary,
  mavenTarget,
  runJava,
  runMaven,
  testRerunArguments,
} from './maven-command.mts';
import { explainedError } from '../../../shared/messages/troubleshooting.mts';
import { linkSentence } from '../../../shared/messages/test-support/link-sentence.mts';

const roots: string[] = [];
const FAKE_MAVEN = path.resolve(import.meta.dirname, '../adapters/fixtures/fake-maven.mjs');

type FileSpec = { text?: string; mode?: number };

function project(files: Readonly<Record<string, FileSpec>> = {}) {
  const root = realpathSync(mkdtempSync(path.join(tmpdir(), 'nitpicker-maven-')));
  roots.push(root);
  for (const [name, { text = '', mode = 0o644 }] of Object.entries(files)) {
    writeFileSync(path.join(root, name), text);
    chmodSync(path.join(root, name), mode);
  }
  return root;
}

afterEach(() => {
  vi.unstubAllEnvs();
  for (const root of roots.splice(0)) {
    rmSync(root, { recursive: true, force: true });
  }
});

describe.skipIf(process.platform === 'win32')('mavenTarget', () => {
  const args = ['--quiet', 'test'];

  it('runs the configured command, then the wrapper, then mvn from the PATH', () => {
    const withWrapper = project({ mvnw: { text: '#!/bin/sh\n', mode: 0o755 } });

    expect(mavenTarget({ projectRoot: withWrapper, configured: '/opt/mvn', args })).toEqual({
      command: '/opt/mvn',
      args,
      shell: false,
    });
    expect(mavenTarget({ projectRoot: withWrapper, configured: undefined, args })).toEqual({
      command: path.join(withWrapper, 'mvnw'),
      args,
      shell: false,
    });
    expect(mavenTarget({ projectRoot: project(), configured: undefined, args })).toEqual({
      command: 'mvn',
      args,
      shell: false,
    });
  });

  it('uses mvnw.cmd on Windows', () => {
    const root = project({ 'mvnw.cmd': {} });

    expect(mavenTarget({ projectRoot: root, args, platform: 'win32' })).toEqual({
      command: `"${path.join(root, 'mvnw.cmd')}"`,
      args: args.map((arg) => `"${arg}"`),
      shell: true,
    });
  });

  it('reports the Maven errors without the help boilerplate', () => {
    const maven = project({
      mvn: {
        text: [
          '#!/bin/sh',
          'echo "Picked up JAVA_TOOL_OPTIONS: -Dx=y" >&2',
          'echo "[INFO] Scanning for projects..."',
          'echo "[ERROR] COMPILATION ERROR :"',
          'echo "[ERROR] /src/A.java:[3,1] class, interface, enum, or record expected"',
          'echo "[ERROR] "',
          'echo "[ERROR] -> [Help 1]"',
          'echo "[ERROR] Re-run Maven using the -X switch to enable full debug logging."',
          'exit 1',
        ].join('\n'),
        mode: 0o755,
      },
    });
    const root = project();

    expect(() =>
      runMaven({ projectRoot: root, maven: path.join(maven, 'mvn'), args: ['test'] }),
    ).toThrow(
      `Maven failed in ${root}:\n[ERROR] COMPILATION ERROR :\n[ERROR] /src/A.java:[3,1] class, interface, enum, or record expected`,
    );
  });
});

describe.skipIf(process.platform === 'win32')('the Maven options of a run', () => {
  it('limits only a short run to the fast compiler', () => {
    vi.stubEnv('MAVEN_OPTS', '-Xmx1g');
    const root = project({ mvn: { text: '#!/bin/sh\necho "$MAVEN_OPTS"\n', mode: 0o755 } });
    const run = { projectRoot: root, maven: path.join(root, 'mvn'), args: ['help'] };

    expect([runMaven(run), runMaven({ ...run, length: 'short' })]).toEqual([
      '-Xmx1g\n',
      '-XX:TieredStopAtLevel=1 -XX:ReservedCodeCacheSize=240m -Xmx1g\n',
    ]);
  });
});

describe.skipIf(process.platform === 'win32')('Maven failures', () => {
  it('names the ways to provide Maven when it is not installed', () => {
    const root = project();

    expect(() =>
      runMaven({ projectRoot: root, maven: path.join(root, 'no-such-mvn'), args: ['test'] }),
    ).toThrow(
      explainedError(
        `${path.join(root, 'no-such-mvn')} was not found. Add the Maven wrapper (mvnw) to the project, put mvn on the PATH, or set NITPICKER_MAVEN`,
      ),
    );
  });

  it('names the time limit and the skipped cleanup when Maven runs too long', () => {
    const root = project();
    const maven = project({ mvn: { text: '#!/bin/sh\nexec sleep 5\n', mode: 0o755 } });

    expect(() =>
      runMaven({
        projectRoot: root,
        maven: path.join(maven, 'mvn'),
        args: ['verify'],
        timeoutMs: 300,
      }),
    ).toThrow(
      explainedError(
        `Maven did not finish in ${root} within 0.3 s and was stopped. Its post-integration-test ` +
          'steps may not have run, so containers or servers the build started may still be running. ' +
          'Set NITPICKER_MAVEN_TIMEOUT_MINUTES to give each Maven command more time',
      ),
    );
  });

  it('names the signal when Maven is killed, with the memory remedy', () => {
    const root = project();
    const maven = project({ mvn: { text: '#!/bin/sh\nkill -KILL $$\n', mode: 0o755 } });

    expect(() =>
      runMaven({ projectRoot: root, maven: path.join(maven, 'mvn'), args: ['verify'] }),
    ).toThrow(
      `Maven was killed by SIGKILL (usually the out-of-memory killer; run fewer jobs at once`,
    );
  });

  it('keeps the exit code and says when a Java tool printed nothing', () => {
    const run = (exit: number) =>
      runJava({
        tool: 'PIT',
        java: path.join(
          project({ java: { text: `#!/bin/sh\nexit ${String(exit)}\n`, mode: 0o755 } }),
          'java',
        ),
        args: [],
        cwd: project(),
        accept: (result) => result.status === 0,
      });

    expect(() => run(137)).toThrow('PIT failed with exit code 137: no diagnostic output');
  });

  it('passes on a spawn error that is neither a missing program nor a timeout', () => {
    const denied = Object.assign(new Error('spawn denied'), { code: 'EACCES' });
    const spawn = () => ({
      stdout: '',
      stderr: '',
      status: null,
      signal: null,
      error: denied,
    });
    const cwd = project();

    expect(() => runMaven({ projectRoot: cwd, maven: 'mvn', args: ['verify'], spawn })).toThrow(
      denied,
    );
    expect(() => runJava({ tool: 'PIT', java: 'java', args: [], cwd, spawn })).toThrow(denied);
  });

  it('names the signal when Maven or a Java tool is killed after printing output', () => {
    const killed = (stdout: string) => (): SpawnResult => ({
      stdout,
      stderr: '',
      status: null,
      signal: 'SIGKILL',
    });
    const cwd = project();

    expect(() =>
      runMaven({ projectRoot: cwd, maven: 'mvn', args: ['verify'], spawn: killed('[ERROR] heap') }),
    ).toThrow(/killed by SIGKILL[\s\S]*\[ERROR\] heap/u);
    expect(() =>
      runJava({ tool: 'PIT', java: 'java', args: [], cwd, spawn: killed(''), accept: () => false }),
    ).toThrow('PIT was killed by SIGKILL');
  });

  it('reports a failed Maven build of the analyzed project as java/maven-failure', () => {
    const root = project({ 'pom.xml': {} });
    const maven = project({
      mvn: { text: '#!/bin/sh\necho "[ERROR] broken pom"\nexit 1\n', mode: 0o755 },
    });

    expect(analyzeJavaSnapshot(root, { maven: path.join(maven, 'mvn') }).findings).toEqual([
      {
        tool: 'java',
        rule: MAVEN_FAILURE_RULE,
        path: '.',
        identity: MAVEN_FAILURE_RULE,
        message: `Maven failed in ${root}:\n[ERROR] broken pom\n${linkSentence('mavenFails')}`,
        classification: 'tool-error',
      },
    ]);
  });

  it('asks for kotlin-maven-plugin under the kotlin preset when no module applies it', () => {
    const root = project({
      'pom.xml': {
        text: '<project><groupId>demo</groupId><artifactId>demo</artifactId></project>',
      },
    });

    expect(
      analyzeJavaSnapshot(root, { maven: FAKE_MAVEN, policy: { preset: 'kotlin' } }).findings,
    ).toEqual([
      {
        tool: 'kotlin',
        rule: MAVEN_FAILURE_RULE,
        path: '.',
        identity: MAVEN_FAILURE_RULE,
        message: `The kotlin preset needs a Maven project that applies kotlin-maven-plugin; this one does not. Use the java preset for its Java sources. ${linkSentence('mavenFails')}`,
        classification: 'tool-error',
      },
    ]);
  });
});

describe('mavenErrorSummary', () => {
  it('falls back to the whole output without JVM notices when Maven printed no error line', () => {
    expect(
      mavenErrorSummary(
        'Picked up JAVA_TOOL_OPTIONS: -Dx\nError: JAVA_HOME is not defined correctly.\n',
      ),
    ).toBe('Error: JAVA_HOME is not defined correctly.');
    expect(mavenErrorSummary('')).toBe('no diagnostic output');
  });

  it('names the minimum Maven version when Maven is too old for nitpicker', () => {
    expect(mavenErrorSummary('Unrecognized option: --no-transfer-progress\n')).toBe(
      'Unrecognized option: --no-transfer-progress\nnitpicker needs Maven 3.6.3 or newer',
    );
  });
});

describe('testRerunArguments', () => {
  it('turns reruns off unless the project sets a count', () => {
    expect(testRerunArguments()).toEqual([
      '-Dsurefire.rerunFailingTestsCount=0',
      '-Dfailsafe.rerunFailingTestsCount=0',
    ]);
    expect(testRerunArguments({ 'surefire.rerunFailingTestsCount': 2 })).toEqual([
      '-Dsurefire.rerunFailingTestsCount=2',
      '-Dfailsafe.rerunFailingTestsCount=0',
    ]);
  });
});

describe("the engine's log", () => {
  it('is not passed to Maven or to PIT, which run the code of the project', () => {
    vi.stubEnv('NITPICKER_ENGINE_CRASHES', '/log');
    const passed: unknown[] = [];
    const spawn = (
      _command: string,
      _args: readonly string[],
      options?: { env?: Readonly<Record<string, string | undefined>> | undefined },
    ) => {
      passed.push(options?.env?.['NITPICKER_ENGINE_CRASHES'] ?? 'none');
      return { pid: 1, output: [], status: 0, signal: null, stdout: '', stderr: '' };
    };
    const cwd = project();

    runMaven({ projectRoot: cwd, args: ['test'], spawn });
    runJava({ tool: 'PIT', java: 'java', args: [], cwd, environment: 'without-engine-log', spawn });

    expect(passed).toEqual(['none', 'none']);
  });
});

describe('a Java tool that does not run the code of the project', () => {
  it('gets only options that a shared tool JVM takes', () => {
    const hosted: boolean[] = [];
    const spawn = (_command: string, _args: readonly string[], options: object = {}) => {
      hosted.push(onlyPlainOptions(options));
      return { pid: 1, output: [], status: 0, signal: null, stdout: '', stderr: '' };
    };

    runJava({ tool: 'Checkstyle', java: 'java', args: [], cwd: project(), spawn });

    expect(hosted).toEqual([true]);
  });
});
