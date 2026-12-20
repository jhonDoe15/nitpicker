import { withBuildSessions } from '../../../../../shared/engine/module/session/build-sessions.mts';
import { openGradleHosts } from '../../../builds/host/gradle/gradle-hosts.mts';
import { gradleWorkerArguments } from '../../gradle-wrapper/memory/gradle-memory.mts';
import { type JavaPolicy, callUntyped } from '../../typed/java-values.mts';
import { fieldOf } from '../../../../../shared/values/readers.mts';

type KotlinArgumentsRun = (kotlinArguments: readonly string[]) => void;
type CommonRun = {
  readonly environment?: Readonly<Record<string, string | undefined>> | undefined;
  readonly reportBase: string;
  readonly policy?: JavaPolicy | undefined;
  readonly reviewPlan?: string | undefined;
};

const SESSIONS_PROPERTY = 'nitpicker.engineSessions';
const GRADLE_FLAGS = ['--console=plain', '--quiet', '--no-configuration-cache', '--continue'];

export function lintBaselineProperties({ snapshot, baselineRoot }: JavaPolicy = {}): string[] {
  return snapshot === 'head' && baselineRoot !== undefined
    ? [`-Pnitpicker.lintBaseline=${baselineRoot}`]
    : [];
}

export function withKotlinArguments(kotlinRun: unknown, run: KotlinArgumentsRun): void {
  const withArguments = fieldOf(kotlinRun, 'withArguments');
  if (typeof withArguments === 'function') {
    callUntyped(withArguments, run);
    return;
  }
  run([]);
}

export function withGradleHosts(
  request: Parameters<typeof openGradleHosts>[0],
  run: (hostArguments: readonly string[]) => void,
): void {
  const hosts = openGradleHosts(request);
  try {
    withBuildSessions((sessions) => {
      run([
        ...hosts.arguments,
        ...(sessions === undefined ? [] : [`-P${SESSIONS_PROPERTY}=${sessions.directory}`]),
      ]);
    });
  } finally {
    hosts.stop();
  }
}

export function commonArguments(
  projectRoot: string,
  { environment, reportBase, policy, reviewPlan }: CommonRun,
  [hostArguments, kotlinArguments]: readonly [readonly string[], readonly string[]],
): string[] {
  return [
    ...GRADLE_FLAGS,
    ...gradleWorkerArguments(projectRoot, environment ?? {}),
    `-Pnitpicker.reportDir=${reportBase}`,
    `-Pnitpicker.node=${process.execPath}`,
    ...hostArguments,
    ...lintBaselineProperties(policy),
    ...(reviewPlan === undefined ? [] : [`-Pnitpicker.reviewPlan=${reviewPlan}`]),
    ...kotlinArguments,
  ];
}
