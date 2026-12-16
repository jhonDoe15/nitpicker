import { type ChildProcess, spawn, spawnSync } from 'node:child_process';
import { once } from 'node:events';
import {
  chmodSync,
  existsSync,
  mkdirSync,
  mkdtempSync,
  readdirSync,
  readFileSync,
  realpathSync,
  rmSync,
  writeFileSync,
} from 'node:fs';
import { tmpdir } from 'node:os';
import path from 'node:path';
import { afterEach, describe, expect, it, vi } from 'vitest';
import {
  type StubPlan,
  startGradleDaemon,
  stopUnusedDaemons,
  stubFolder,
  stubPlan,
} from './gradle-prestart.mts';
import { gradleBuildRoot, gradleWrapperScript } from '../gradle-command.mts';
import { runGradleStage } from '../../red-base/gradle-stage.mts';
import { entry } from '../../../entry.mts';
import { fieldOf } from '../../../../../shared/values/readers.mts';

type Files = Readonly<Record<string, string>>;

const roots: string[] = [];
const JVM_ARGS = 'org.gradle.jvmargs=-Xmx4096m -Dfile.encoding=UTF-8\n';
const PROPERTIES = `${JVM_ARGS}org.gradle.unsafe.isolated-projects=true\n`;
const DAEMON_JVM = 'toolchainVersion=21\n';
const DAEMON_JVM_FILE = path.join('gradle', 'gradle-daemon-jvm.properties');
const WRAPPER = '#!/bin/sh\nexit 0\n';
const STUB_FOLDER = /^nitpicker-gradle-prestart-\w+$/u;
// Polls for the file in $1 for up to four seconds while the caller stays blocked in spawnSync.
const WAIT_FOR_FILE =
  'i=0; while [ ! -e "$1" ] && [ "$i" -lt 40 ]; do sleep 0.1; i=$((i + 1)); done; [ -e "$1" ]';
const BUILD_LINE =
  '[INFO] [org.gradle.launcher.daemon.server.DefaultIncomingConnectionHandler] Received command:';

function folder(files: Files = {}): string {
  const root = realpathSync(mkdtempSync(path.join(tmpdir(), 'nitpicker-prestart-test-')));
  roots.push(root);
  for (const [name, text] of Object.entries(files)) {
    mkdirSync(path.dirname(path.join(root, name)), { recursive: true });
    writeFileSync(path.join(root, name), text);
  }
  if (files['gradlew'] !== undefined) {
    chmodSync(path.join(root, 'gradlew'), 0o755);
  }
  return root;
}

function gradleProject(extra: Files = {}): string {
  return folder({
    gradlew: WRAPPER,
    'settings.gradle': "rootProject.name = 'shop'\n",
    'gradle.properties': PROPERTIES,
    [DAEMON_JVM_FILE]: DAEMON_JVM,
    ...extra,
  });
}

function environmentFor(userHome: string): Record<string, string> {
  return {
    PATH: '/usr/bin:/bin',
    JAVA_HOME: '/opt/jdk-21',
    JDK_JAVA_OPTIONS: '-Xmx1g',
    GRADLE_USER_HOME: userHome,
  };
}

function realInvocations(projectRoot: string, environment: Record<string, string>): unknown[] {
  const calls: unknown[] = [];
  const fakeSpawn = (_node: string, _args: string[], options: { readonly input: string }) => {
    calls.push(JSON.parse(options.input));
    return { status: 0, stdout: JSON.stringify({ status: 0, stdout: '', stderr: '' }) };
  };
  runGradleStage({
    args: ['--console=plain', '--quiet', '-I', 'nitpicker.init.gradle', 'nitpickerJava'],
    projectRoot,
    gradle: undefined,
    budget: {},
    reportBase: folder(),
    since: 0,
    checkTests: false,
    spawn: fakeSpawn,
    environment,
  });
  return calls;
}

function finishedChild(): ChildProcess {
  return spawn('true', [], { stdio: 'ignore' });
}

function recordingLaunch(plans: StubPlan[]) {
  return (plan: StubPlan): ChildProcess => {
    plans.push(plan);
    return finishedChild();
  };
}

function daemonLog(userHome: string, pid: number, directories: readonly string[]): void {
  const versionFolder = path.join(userHome, 'daemon', '8.10.2');
  mkdirSync(versionFolder, { recursive: true });
  const lines = directories.map(
    (directory, index) => `${BUILD_LINE} Build{id=b${String(index)}, currentDir=${directory}}.`,
  );
  writeFileSync(path.join(versionFolder, `daemon-${String(pid)}.out.log`), `${lines.join('\n')}\n`);
}

function startedStubs(userHome: string): StubPlan[] {
  const plans: StubPlan[] = [];
  startGradleDaemon(gradleProject(), {
    environment: environmentFor(userHome),
    launch: recordingLaunch(plans),
  });
  return plans;
}

function stubCwd(plans: readonly StubPlan[]): string {
  return plans[0]?.options.cwd ?? '';
}

afterEach(() => {
  stopUnusedDaemons(() => undefined);
  vi.unstubAllEnvs();
  for (const root of roots.splice(0)) {
    rmSync(root, { recursive: true, force: true });
  }
});

describe.skipIf(process.platform === 'win32')('the Gradle daemon pre-start', () => {
  it('starts the daemon with the command, shell and environment of the real build', () => {
    const projectRoot = gradleProject();
    const environment = environmentFor(folder());
    const plan = stubPlan(projectRoot, environment, folder());
    const [real, ...more] = realInvocations(projectRoot, environment);
    const realArgs: unknown = fieldOf(real, 'args');

    expect(more).toEqual([]);
    expect(plan.command).toBe(fieldOf(real, 'command'));
    expect(plan.command).toBe(path.join(projectRoot, 'gradlew'));
    expect(plan.options.shell).toBe(fieldOf(fieldOf(real, 'options'), 'shell'));
    expect(plan.options.env).toEqual(fieldOf(fieldOf(real, 'options'), 'env'));
    expect(plan.args).toEqual([
      '-Dorg.gradle.unsafe.isolated-projects=false',
      '--console=plain',
      '--quiet',
      'help',
    ]);
    expect(Array.isArray(realArgs) ? realArgs[0] : undefined).toBe(plan.args[0]);
  });

  it('gives the stub build the daemon settings of the build root and nothing of nitpicker', () => {
    const root = gradleProject({ 'orders/build.gradle': "plugins { id 'java' }\n" });
    const stub = stubFolder(path.join(root, 'orders'));
    roots.push(stub);

    expect(readdirSync(stub).toSorted()).toEqual([
      'gradle',
      'gradle.properties',
      'settings.gradle',
    ]);
    expect(readFileSync(path.join(stub, 'gradle.properties'), 'utf8')).toBe(PROPERTIES);
    expect(readFileSync(path.join(stub, DAEMON_JVM_FILE), 'utf8')).toBe(DAEMON_JVM);
    expect(readFileSync(path.join(stub, 'settings.gradle'), 'utf8')).toBe('');
  });

  it('gives a build without daemon settings an empty stub build', () => {
    const stub = stubFolder(folder({ gradlew: WRAPPER, 'build.gradle': '' }));
    roots.push(stub);

    expect(readdirSync(stub)).toEqual(['settings.gradle']);
  });

  it('starts one stub per daemon setup', () => {
    const projectRoot = gradleProject();
    const plans: StubPlan[] = [];
    const request = { environment: environmentFor(folder()), launch: recordingLaunch(plans) };

    startGradleDaemon(projectRoot, request);
    startGradleDaemon(projectRoot, request);

    expect(plans).toHaveLength(1);
    expect(path.dirname(stubCwd(plans))).toBe(realpathSync(tmpdir()));
    expect(path.basename(stubCwd(plans))).toMatch(STUB_FOLDER);
    expect(existsSync(path.join(stubCwd(plans), 'gradle.properties'))).toBe(true);
  });

  it.each([
    ['a configured Gradle', () => gradleProject(), { NITPICKER_GRADLE: '/opt/gradle/bin/gradle' }],
    ['a build without the wrapper', () => folder({ 'build.gradle': '' }), {}],
    ['a Maven build', () => folder({ gradlew: WRAPPER, 'pom.xml': '<project/>' }), {}],
  ])('starts nothing for %s', (_name, projectOf, extra) => {
    const plans: StubPlan[] = [];
    const projectRoot = projectOf();

    startGradleDaemon(projectRoot, {
      buildTool: existsSync(path.join(projectRoot, 'pom.xml')) ? 'maven' : undefined,
      environment: { ...environmentFor(folder()), ...extra },
      launch: recordingLaunch(plans),
    });

    expect(plans).toEqual([]);
  });

  it('never fails the run when the stub cannot start', () => {
    const plans: StubPlan[] = [];

    expect(() => {
      startGradleDaemon(gradleProject(), {
        environment: environmentFor(folder()),
        launch: (plan) => {
          plans.push(plan);
          throw new Error('spawn EACCES');
        },
      });
    }).not.toThrow();
    expect(plans).toHaveLength(1);
    expect(existsSync(stubCwd(plans))).toBe(false);
  });

  it('stops the daemon the stub started when no build used it', () => {
    const userHome = folder();
    const plans = startedStubs(userHome);
    daemonLog(userHome, 4242, [stubCwd(plans)]);
    const stopped: number[] = [];

    stopUnusedDaemons((pid) => stopped.push(pid));

    expect(stopped).toEqual([4242]);
    expect(existsSync(stubCwd(plans))).toBe(false);
  });

  it('keeps the daemon the real build ran in', () => {
    const userHome = folder();
    const plans = startedStubs(userHome);
    daemonLog(userHome, 4242, [stubCwd(plans), '/work/shop']);
    const stopped: number[] = [];

    stopUnusedDaemons((pid) => stopped.push(pid));

    expect(stopped).toEqual([]);
  });

  it('never stops a daemon that was running before the stub reached it', () => {
    const userHome = folder();
    const plans = startedStubs(userHome);
    daemonLog(userHome, 4242, ['/work/billing', stubCwd(plans)]);
    daemonLog(userHome, 4343, ['/work/billing']);
    const stopped: number[] = [];

    stopUnusedDaemons((pid) => stopped.push(pid));

    expect(stopped).toEqual([]);
  });

  it('stops nothing when no daemon log names the stub', () => {
    startedStubs(folder());
    const stopped: number[] = [];

    stopUnusedDaemons((pid) => stopped.push(pid));

    expect(stopped).toEqual([]);
  });

  it('ends a stub that is still running at exit', async () => {
    const sleeper = spawn('sleep', ['30'], { stdio: 'ignore' });
    const exited = once(sleeper, 'exit');
    startGradleDaemon(gradleProject(), {
      environment: environmentFor(folder()),
      launch: () => sleeper,
    });

    stopUnusedDaemons(() => undefined);

    expect(await exited).toEqual([null, 'SIGTERM']);
  });

  it('runs the stub from the Java head facts while the run is blocked in synchronous work', () => {
    const userHome = folder();
    vi.stubEnv('GRADLE_USER_HOME', userHome);
    vi.stubEnv('NITPICKER_GRADLE', '');
    const projectRoot = gradleProject({
      gradlew: '#!/bin/sh\nh=$GRADLE_USER_HOME\npwd > "$h/next" && mv "$h/next" "$h/stub"\n',
      'build.gradle': "plugins { id 'java' }\n",
    });
    const written = path.join(userHome, 'stub');

    const facts = entry.headFacts?.(projectRoot, { preset: 'java' }, {});
    const blocked = spawnSync('sh', ['-c', WAIT_FOR_FILE, 'wait', written]);
    const stub = readFileSync(written, 'utf8').trim();
    daemonLog(userHome, 4545, [stub]);
    const stopped: number[] = [];

    stopUnusedDaemons((pid) => stopped.push(pid));

    expect(facts).toEqual({});
    expect(blocked.status).toBe(0);
    expect(path.basename(stub)).toMatch(STUB_FOLDER);
    expect(stopped).toEqual([4545]);
  });
});

describe('the Gradle build the stub copies', () => {
  it('is the nearest folder with a settings file', () => {
    const root = folder({ 'settings.gradle.kts': '', 'api/build.gradle.kts': '' });

    expect(gradleBuildRoot(path.join(root, 'api'))).toBe(root);
  });

  it('is the project itself when no settings file is found', () => {
    const root = folder({ '.git/HEAD': '', 'build.gradle': '' });

    expect(gradleBuildRoot(root)).toBe(root);
  });

  it('runs the wrapper script of the platform', () => {
    const root = folder({ 'gradlew.bat': '@echo off\n', 'settings.gradle': '' });

    expect(gradleWrapperScript(root, 'win32')).toBe(path.join(root, 'gradlew.bat'));
    expect(gradleWrapperScript(root, 'linux')).toBeUndefined();
  });
});
