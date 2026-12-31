import {
  sessionsTurnedOff,
  stopSessions,
} from '../../../../../shared/engine/module/session/build-sessions.mts';
import { SESSIONS_VARIABLE } from '../../../../../shared/engine/module/session/session-launch.mts';
import { HOSTS_PROPERTY } from '../../../builds/host/gradle/gradle-hosts.mts';
import {
  HOSTS_OFF_VARIABLE,
  HOSTS_VARIABLE,
} from '../../../builds/host/config/host-environment.config.mts';
import { stopAllHosts } from '../../../builds/host/session/host-session.mts';
import { MEMORY_LOST } from './gradle-memory.mts';

type Environment = Readonly<Record<string, string | undefined>>;

export type GradleRun = {
  readonly args: readonly string[];
  readonly environment: Environment;
};

const WORKERS = '--max-workers=';
const SESSIONS_PROPERTY = '-Pnitpicker.engineSessions=';
const HOSTS_ARGUMENT = `-P${HOSTS_PROPERTY}=`;
const SESSIONS_OFF_VARIABLE = 'NITPICKER_NO_ENGINE_SESSIONS';
const LEAN_ADVICE =
  'nitpicker: the Gradle build ran out of memory; running it again with one worker and without idle engine or tool processes (slower)\n';

function valueOf(args: readonly string[], prefix: string): string | undefined {
  return args.find((argument) => argument.startsWith(prefix))?.slice(prefix.length);
}

function leanArguments(args: readonly string[]): string[] {
  const dropped = [WORKERS, SESSIONS_PROPERTY, HOSTS_ARGUMENT];
  const kept = args.filter((argument) => !dropped.some((prefix) => argument.startsWith(prefix)));
  return [...kept, `${WORKERS}1`];
}

function leanEnvironment(environment: Environment): Environment {
  const kept = Object.entries(environment).filter(
    ([name]) => name !== SESSIONS_VARIABLE && name !== HOSTS_VARIABLE,
  );
  return {
    ...Object.fromEntries(kept),
    [SESSIONS_OFF_VARIABLE]: '1',
    [HOSTS_OFF_VARIABLE]: '1',
  };
}

/**
 * The same build with as little held in memory as nitpicker can manage, for a run whose output says that the machine
 * ran out of it. Undefined when the output says something else, or the run was already this small. Stops the engine
 * sessions and tool JVMs the first run left behind.
 */
export function leanRerun(
  { args, environment }: GradleRun,
  output: string,
  warn: { readonly write: (text: string) => unknown },
): GradleRun | undefined {
  if (!MEMORY_LOST.test(output) || sessionsTurnedOff({ ...environment })) {
    return undefined;
  }
  const sessions = valueOf(args, SESSIONS_PROPERTY);
  const hosts = valueOf(args, HOSTS_ARGUMENT);
  if (sessions !== undefined) {
    stopSessions(sessions);
  }
  if (hosts !== undefined) {
    stopAllHosts(hosts);
  }
  warn.write(LEAN_ADVICE);
  return { args: leanArguments(args), environment: leanEnvironment(environment) };
}
