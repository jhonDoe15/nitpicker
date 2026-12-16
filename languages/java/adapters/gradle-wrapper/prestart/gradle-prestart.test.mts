import { type ChildProcess, spawn } from 'node:child_process';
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

type Files = Readonly<Record<string, string>>;
type Invocation = {
  readonly command: string;
  readonly args: readonly string[];
  readonly options: { readonly shell: boolean; readonly env: Record<string, string> };
};

const roots: string[] = [];
const JVM_ARGS = 'org.gradle.jvmargs=-Xmx4096m -Dfile.encoding=UTF-8\n';
const PROPERTIES = `${JVM_ARGS}org.gradle.unsafe.isolated-projects=true\n`;
const DAEMON_JVM = 'toolchainVersion=21\n';
const DAEMON_JVM_FILE = path.join('gradle', 'gradle-daemon-jvm.properties');
const WRAPPER = '#!/bin/sh\nexit 0\n';
const WAIT_LIMIT_MS = 10_000;
const WAIT_STEP_MS = 50;

function folder(files: Files = {}): string {
  const root = realpathSync(mkdtempSync(path.join(tmpdir(), 'nitpicker-prestart-test-')));
  roots.push(root);
  for (const [name, text] of Object.entries(files)) {
    mkdirSync(path.dirname(path.join(root, name)), { recursive: true });
    writeFileSync(path.join(root, name), text);
  }
  chmodSync(root, 0o755);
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

function realInvocation(projectRoot: string, environment: Record<string, string>): Invocation {
  const calls: Invocation[] = [];
  const fakeSpawn = (_node: string, _args: string[], options: { readonly input: string }) => {
    calls.push(JSON.parse(options.input) as Invocation);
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
  expect(calls).toHaveLength(1);
  return calls[0] as Invocation;
}

type FakeChild = ChildProcess & { readonly events: string[] };

function fakeChild(): FakeChild {
  const events: string[] = [];
  const child = {
    events,
    pid: undefined,
    exitCode: 0,
    signalCode: null,
    on: () => child,
    unref: () => {
      events.push('unref');
    },
  };
  return child as unknown as FakeChild;
}

function recordingLaunch(plans: StubPlan[], child: ChildProcess = fakeChild()) {
  return (plan: StubPlan): ChildProcess => {
    plans.push(plan);
    return child;
  };
}

function daemonLog(userHome: string, pid: number, directories: readonly string[]): void {
  const versionFolder = path.join(userHome, 'daemon', '8.10.2');
  mkdirSync(versionFolder, { recursive: true });
  writeFileSync(path.join(versionFolder, 'registry.bin'), '');
  const lines = directories.map(
    (directory, index) =>
      `2026-01-01T00:00:0${String(index)}.000+0000 [INFO] [org.gradle.launcher.daemon.server.DefaultIncomingConnectionHandler] Received command: Build{id=b${String(index)}, currentDir=${directory}}.`,
  );
  writeFileSync(path.join(versionFolder, `daemon-${String(pid)}.out.log`), `${lines.join('\n')}\n`);
}

function startedStub(userHome: string, projectRoot = gradleProject()): StubPlan {
  const plans: StubPlan[] = [];
  startGradleDaemon(projectRoot, {
    environment: environmentFor(userHome),
    launch: recordingLaunch(plans),
  });
  expect(plans).toHaveLength(1);
  return plans[0] as StubPlan;
}

async function stubFolderWritten(file: string): Promise<string> {
  for (let waited = 0; !existsSync(file) && waited < WAIT_LIMIT_MS; waited += WAIT_STEP_MS) {
    await new Promise((resolve) => setTimeout(resolve, WAIT_STEP_MS));
  }
  return readFileSync(file, 'utf8').trim();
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
    const real = realInvocation(projectRoot, environment);

    expect(plan.command).toBe(real.command);
    expect(plan.command).toBe(path.join(projectRoot, 'gradlew'));
    expect(plan.shell).toBe(real.options.shell);
    expect(plan.env).toEqual(real.options.env);
    expect(plan.args).toEqual([
      '-Dorg.gradle.unsafe.isolated-projects=false',
      '--console=plain',
      '--quiet',
      'help',
    ]);
    expect(real.args[0]).toBe(plan.args[0]);
  });

  it('gives the stub build the daemon settings of the build root and nothing of nitpicker', () => {
    const root = gradleProject({ 'orders/build.gradle': "plugins { id 'java' }\n" });
    const stub = stubFolder(path.join(root, 'orders'));
    roots.push(stub);

    expect(readdirSync(stub).toSorted()).toEqual(['gradle', 'gradle.properties', 'settings.gradle']);
    expect(readFileSync(path.join(stub, 'gradle.properties'), 'utf8')).toBe(PROPERTIES);
    expect(readFileSync(path.join(stub, DAEMON_JVM_FILE), 'utf8')).toBe(DAEMON_JVM);
    expect(readFileSync(path.join(stub, 'settings.gradle'), 'utf8')).toBe('');
  });

  it('gives a build without daemon settings an empty stub build', () => {
    const stub = stubFolder(folder({ gradlew: WRAPPER, 'build.gradle': '' }));
    roots.push(stub);

    expect(readdirSync(stub)).toEqual(['settings.gradle']);
  });

  it('starts one stub per daemon setup and detaches from it', () => {
    const userHome = folder();
    const projectRoot = gradleProject();
    const plans: StubPlan[] = [];
    const child = fakeChild();
    const request = { environment: environmentFor(userHome), launch: recordingLaunch(plans, child) };

    startGradleDaemon(projectRoot, request);
    startGradleDaemon(projectRoot, request);

    expect(plans).toHaveLength(1);
    expect(child.events).toEqual(['unref']);
    expect(plans[0]?.cwd).toMatch(/nitpicker-gradle-prestart-/u);
    expect(existsSync(path.join(plans[0]?.cwd ?? '', 'gradle.properties'))).toBe(true);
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
    expect(existsSync(plans[0]?.cwd ?? '')).toBe(false);
  });

  it('stops the daemon the stub started when no build used it', () => {
    const userHome = folder();
    const plan = startedStub(userHome);
    daemonLog(userHome, 4242, [plan.cwd]);
    const stopped: number[] = [];

    stopUnusedDaemons((pid) => stopped.push(pid));

    expect(stopped).toEqual([4242]);
    expect(existsSync(plan.cwd)).toBe(false);
  });

  it('keeps the daemon the real build ran in', () => {
    const userHome = folder();
    const plan = startedStub(userHome);
    daemonLog(userHome, 4242, [plan.cwd, '/work/shop']);
    const stopped: number[] = [];

    stopUnusedDaemons((pid) => stopped.push(pid));

    expect(stopped).toEqual([]);
  });

  it('never stops a daemon that was running before the stub reached it', () => {
    const userHome = folder();
    const plan = startedStub(userHome);
    daemonLog(userHome, 4242, ['/work/billing', plan.cwd]);
    daemonLog(userHome, 4343, ['/work/billing']);
    const stopped: number[] = [];

    stopUnusedDaemons((pid) => stopped.push(pid));

    expect(stopped).toEqual([]);
  });

  it('stops nothing when no daemon log names the stub', () => {
    const missingHome = folder();
    startedStub(missingHome);
    const stopped: number[] = [];

    stopUnusedDaemons((pid) => stopped.push(pid));

    expect(stopped).toEqual([]);
  });

  it('ends a stub client that is still running at exit', async () => {
    const sleeper = spawn('sleep', ['30'], { detached: true, stdio: 'ignore' });
    const exited = once(sleeper, 'exit');
    startGradleDaemon(gradleProject(), {
      environment: environmentFor(folder()),
      launch: () => sleeper,
    });

    stopUnusedDaemons(() => undefined);

    expect(await exited).toEqual([null, 'SIGKILL']);
  });

  it('starts the stub from the Java head facts and reports the facts unchanged', async () => {
    const userHome = folder();
    vi.stubEnv('GRADLE_USER_HOME', userHome);
    vi.stubEnv('NITPICKER_GRADLE', '');
    const projectRoot = gradleProject({
      gradlew: '#!/bin/sh\npwd > "$GRADLE_USER_HOME/stub-folder"\n',
      'build.gradle': "plugins { id 'java' }\n",
    });
    const facts = entry.headFacts?.(projectRoot, { preset: 'java' }, {});
    const stub = await stubFolderWritten(path.join(userHome, 'stub-folder'));
    daemonLog(userHome, 4545, [stub]);
    const stopped: number[] = [];

    stopUnusedDaemons((pid) => stopped.push(pid));

    expect(facts).toEqual({});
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
