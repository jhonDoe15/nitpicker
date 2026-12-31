import { existsSync, writeFileSync } from 'node:fs';
import path from 'node:path';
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
const RERUN_MARKER = 'lean-rerun';
const RERUN_NOTE =
  'The Gradle build ran out of memory, so it was run again with one worker and without engine sessions or idle tool JVMs. ' +
  'These results are from the second run, which is slower: give the machine more memory to avoid it.';

type Noted = {
  readonly reportBase: string;
  readonly warn: { readonly write: (text: string) => unknown };
};

/** The run note of a build that `leanRerun` ran a second time, none for any other build. */
export function leanRerunNotes(reportBase: string): { tool: string; message: string }[] {
  return existsSync(path.join(reportBase, RERUN_MARKER))
    ? [{ tool: 'java', message: RERUN_NOTE }]
    : [];
}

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
  { reportBase, warn }: Noted,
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
  writeFileSync(path.join(reportBase, RERUN_MARKER), '');
  warn.write(`nitpicker: ${RERUN_NOTE}\n`);
  return { args: leanArguments(args), environment: leanEnvironment(environment) };
}
