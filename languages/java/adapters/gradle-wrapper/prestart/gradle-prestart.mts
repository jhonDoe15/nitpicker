import { type ChildProcess, spawn } from 'node:child_process';
import {
  copyFileSync,
  mkdirSync,
  mkdtempSync,
  realpathSync,
  statSync,
  writeFileSync,
} from 'node:fs';
import { tmpdir } from 'node:os';
import path from 'node:path';
import { gradleBuildRoot, gradleTarget, gradleWrapperScript } from '../gradle-command.mts';
import { gradleOptions } from '../gradle-stages.mts';
import type { GradleOptions } from '../gradle-process.mts';
import { detectJavaBuild } from '../../../catalog/java-build.mts';
import { removeQuietly } from '../../../builds/cleanup/remove-quietly.mts';
import { attempt } from '../../../../../shared/values/attempt/attempt.mts';

type Environment = Readonly<Record<string, string | undefined>>;
export type StubPlan = {
  readonly command: string;
  readonly args: readonly string[];
  readonly options: GradleOptions;
};
type Launch = (plan: StubPlan) => ChildProcess;
type Stub = { readonly folder: string; readonly child: ChildProcess };
export type PrestartRequest = {
  readonly buildTool?: string | undefined;
  readonly environment: Environment;
  readonly launch?: Launch;
};

// The stub's daemon keeps this idle timeout for life, also when the real build reuses it: an unused
// stub daemon and the run's daemon both end three minutes after their last build, not three hours.
const STUB_IDLE_TIMEOUT_MS = 3 * 60 * 1000;
const STUB_ARGS = [
  `-Dorg.gradle.daemon.idletimeout=${String(STUB_IDLE_TIMEOUT_MS)}`,
  '--console=plain',
  '--quiet',
  'help',
];
const DAEMON_FILES = ['gradle.properties', path.join('gradle', 'gradle-daemon-jvm.properties')];

function stubRegistry() {
  const stubs = new Map<string, Stub>();
  return {
    has: (key: string): boolean => stubs.has(key),
    isEmpty: (): boolean => stubs.size === 0,
    add(key: string, stub: Stub): void {
      stubs.set(key, stub);
    },
    takeAll(): Stub[] {
      const all = [...stubs.values()];
      stubs.clear();
      return all;
    },
  };
}

const started = stubRegistry();

export function stubPlan(projectRoot: string, environment: Environment, folder: string): StubPlan {
  const target = gradleTarget({ projectRoot, configured: undefined, args: STUB_ARGS, environment });
  const options = gradleOptions(target.shell, {
    projectRoot,
    budget: {},
    spawn: undefined,
    environment,
  });
  return { command: target.command, args: target.args, options: { ...options, cwd: folder } };
}

export function stubFolder(projectRoot: string): string {
  const folder = realpathSync(mkdtempSync(path.join(tmpdir(), 'nitpicker-gradle-prestart-')));
  writeFileSync(path.join(folder, 'settings.gradle'), '');
  const root = gradleBuildRoot(projectRoot);
  for (const name of DAEMON_FILES) {
    const source = path.join(root, name);
    if (statSync(source, { throwIfNoEntry: false })?.isFile() === true) {
      mkdirSync(path.dirname(path.join(folder, name)), { recursive: true });
      copyFileSync(source, path.join(folder, name));
    }
  }
  return folder;
}

// Spawns the wrapper itself: the parent spends the run in synchronous work, so the stub must not
// wait for anything the parent's event loop would deliver later, such as the end of a stdin pipe.
function launchStub({ command, args, options }: StubPlan): ChildProcess {
  return spawn(command, args, {
    cwd: options.cwd,
    env: options.env,
    shell: options.shell === true,
    stdio: 'ignore',
    windowsHide: true,
  });
}

function needsStub(projectRoot: string, { buildTool, environment }: PrestartRequest): boolean {
  return (
    !environment['NITPICKER_GRADLE'] &&
    gradleWrapperScript(projectRoot) !== undefined &&
    detectJavaBuild(projectRoot, buildTool) === 'gradle'
  );
}

function launched(launch: Launch, plan: StubPlan): ChildProcess | undefined {
  const child = attempt(() => launch(plan));
  if (!child.ok) {
    removeQuietly(plan.options.cwd);
    return undefined;
  }
  child.value.on('error', () => undefined);
  child.value.unref();
  return child.value;
}

function start(projectRoot: string, environment: Environment, launch: Launch): void {
  const key = JSON.stringify(stubPlan(projectRoot, environment, ''));
  if (started.has(key)) {
    return;
  }
  const plan = stubPlan(projectRoot, environment, stubFolder(projectRoot));
  const child = launched(launch, plan);
  if (child === undefined) {
    return;
  }
  if (started.isEmpty()) {
    process.once('exit', () => {
      endStubs();
    });
  }
  started.add(key, { folder: plan.options.cwd, child });
}

export function startGradleDaemon(
  projectRoot: string,
  { buildTool, environment, launch = launchStub }: PrestartRequest,
): void {
  attempt(() => {
    if (needsStub(projectRoot, { buildTool, environment })) {
      start(projectRoot, environment, launch);
    }
  });
}

function stopStubClient(child: ChildProcess): void {
  const { pid } = child;
  if (pid !== undefined && child.exitCode === null && child.signalCode === null) {
    attempt(() => process.kill(pid, 'SIGTERM'));
  }
}

// Ends a stub client still running at exit and removes its build; its daemon ends by idle timeout.
export function endStubs(): void {
  for (const stub of started.takeAll()) {
    stopStubClient(stub.child);
    removeQuietly(stub.folder);
  }
}
