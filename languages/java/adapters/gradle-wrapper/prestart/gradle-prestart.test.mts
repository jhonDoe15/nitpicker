import type { JavaSpawn } from '../../typed/java-values.mts';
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
  endStubs,
  startGradleDaemon,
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

function realInvocations(
  projectRoot: string,
  environment: Record<string, string>,
  quick = false,
): unknown[] {
  const calls: unknown[] = [];
  const fakeSpawn: JavaSpawn = (_node, _args, options) => {
    calls.push(JSON.parse(String(options.input)));
    const stdout = JSON.stringify({ status: 0, stdout: '', stderr: '' });
    return { pid: 0, output: [], signal: null, status: 0, stdout, stderr: '' };
  };
  runGradleStage({
    args: ['--console=plain', '--quiet', '-I', 'nitpicker.init.gradle', 'nitpickerJava'],
    projectRoot,
    gradle: undefined,
    budget: {},
    reportBase: folder(),
    since: 0,
    checkTests: false,
    policy: quick ? { quick: true } : {},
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

function stubCwd(plans: readonly StubPlan[]): string {
  return plans[0]?.options.cwd ?? '';
}

afterEach(() => {
  endStubs();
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
      '-Dorg.gradle.daemon.idletimeout=180000',
      '--console=plain',
      '--quiet',
      'help',
    ]);
    expect(Array.isArray(realArgs) ? realArgs[0] : undefined).toBe(plan.args[0]);
  });

  it('sets the fast compiler only for quick builds and lets explicit JVM options win', () => {
    const root = gradleProject();
    const environment = {
      ...environmentFor(folder()),
      JAVA_TOOL_OPTIONS: '-XX:TieredStopAtLevel=4',
    };
    const [quick] = realInvocations(root, environment, true);
    const [full] = realInvocations(root, environment);
    expect(quick).toMatchObject({
      options: {
        env: {
          JAVA_TOOL_OPTIONS:
            '-XX:TieredStopAtLevel=1 -XX:ReservedCodeCacheSize=240m -XX:TieredStopAtLevel=4',
        },
      },
    });
    expect(full).toMatchObject({
      options: { env: { JAVA_TOOL_OPTIONS: '-XX:TieredStopAtLevel=4' } },
    });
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

  it('starts a second stub for another project while the first one is kept', () => {
    const plans: StubPlan[] = [];
    const request = { environment: environmentFor(folder()), launch: recordingLaunch(plans) };

    startGradleDaemon(gradleProject(), request);
    startGradleDaemon(
      gradleProject({ 'gradle.properties': `${JVM_ARGS}org.gradle.parallel=true\n` }),
      request,
    );

    expect(plans.map((plan) => path.basename(plan.options.cwd))).toEqual([
      expect.stringMatching(STUB_FOLDER),
      expect.stringMatching(STUB_FOLDER),
    ]);
    expect(plans[0]?.options.cwd).not.toBe(plans[1]?.options.cwd);
  });

  it('leaves a stub that already exited alone and removes its build', async () => {
    const finished = finishedChild();
    const plans: StubPlan[] = [];
    startGradleDaemon(gradleProject(), {
      environment: environmentFor(folder()),
      launch: (plan) => {
        plans.push(plan);
        return finished;
      },
    });
    await once(finished, 'exit');

    endStubs();

    expect(finished.exitCode).toBe(0);
    expect(existsSync(stubCwd(plans))).toBe(false);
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

  it('ends a stub that is still running at exit and removes its build', async () => {
    const sleeper = spawn('sleep', ['30'], { stdio: 'ignore' });
    const exited = once(sleeper, 'exit');
    const plans: StubPlan[] = [];
    startGradleDaemon(gradleProject(), {
      environment: environmentFor(folder()),
      launch: (plan) => {
        plans.push(plan);
        return sleeper;
      },
    });

    endStubs();

    expect(await exited).toEqual([null, 'SIGTERM']);
    expect(existsSync(stubCwd(plans))).toBe(false);
  });

  it.each([true, false])('starts the stub during synchronous head facts with quick=%s', (quick) => {
    const userHome = folder();
    vi.stubEnv('GRADLE_USER_HOME', userHome);
    vi.stubEnv('NITPICKER_GRADLE', '');
    vi.stubEnv('JAVA_TOOL_OPTIONS', undefined);
    const projectRoot = gradleProject({
      gradlew:
        '#!/bin/sh\nh=$GRADLE_USER_HOME\necho "$JAVA_TOOL_OPTIONS" > "$h/jit"\n' +
        'pwd > "$h/next" && mv "$h/next" "$h/stub"\n',
      'build.gradle': "plugins { id 'java' }\n",
    });
    const written = path.join(userHome, 'stub');

    const facts = entry.headFacts?.(projectRoot, { preset: 'java' }, { quick });
    const blocked = spawnSync('sh', ['-c', WAIT_FOR_FILE, 'wait', written], {
      timeout: 10_000,
    });

    expect(facts).toEqual({});
    expect(blocked.status).toBe(0);
    expect(readFileSync(path.join(userHome, 'jit'), 'utf8').trim()).toBe(
      quick ? '-XX:TieredStopAtLevel=1 -XX:ReservedCodeCacheSize=240m' : '',
    );
    expect(path.basename(readFileSync(written, 'utf8').trim())).toMatch(STUB_FOLDER);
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
