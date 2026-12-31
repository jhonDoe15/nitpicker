import { existsSync, writeFileSync } from 'node:fs';
import path from 'node:path';
import { stopSessions } from '../../../../../shared/engine/module/session/build-sessions.mts';
import { SESSIONS_VARIABLE } from '../../../../../shared/engine/module/session/session-launch.mts';
import { HOSTS_PROPERTY } from '../../../builds/host/gradle/gradle-hosts.mts';
import { stopAllHosts } from '../../../builds/host/session/host-session.mts';
import { pitDeadlineProperties } from '../gradle-invocation.mts';
import type { JavaBudget } from '../../typed/java-run-options.mts';

type Environment = Readonly<Record<string, string | undefined>>;

export type GradleRun = {
  readonly args: readonly string[];
  readonly environment: Environment;
};

const PROCESS_LOST =
  /Gradle build daemon disappeared unexpectedly|finished with non-zero exit value 137\b/u;
const WORKERS = '--max-workers=';
const DEADLINE_PROPERTY = '-Pnitpicker.pit.deadline=';
const SESSIONS_PROPERTY = '-Pnitpicker.engineSessions=';
const HOSTS_ARGUMENT = `-P${HOSTS_PROPERTY}=`;
const SESSIONS_OFF_VARIABLE = 'NITPICKER_NO_ENGINE_SESSIONS';
const RERUN_MARKER = 'lean-rerun';
const RERUN_NOTE =
  'A Gradle build of this run lost a process, as when a machine runs out of memory, so it was run again with one ' +
  'worker and without engine sessions, which is slower: give the machine more memory to avoid it.';

type Noted = {
  readonly reportBase: string;
  readonly budget: JavaBudget;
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

function leanArguments(args: readonly string[], budget: JavaBudget): string[] {
  const dropped = [WORKERS, SESSIONS_PROPERTY, DEADLINE_PROPERTY];
  const kept = args.filter((argument) => !dropped.some((prefix) => argument.startsWith(prefix)));
  return [...kept, ...pitDeadlineProperties(budget), `${WORKERS}1`];
}

function leanEnvironment(environment: Environment): Environment {
  const kept = Object.entries(environment).filter(([name]) => name !== SESSIONS_VARIABLE);
  return { ...Object.fromEntries(kept), [SESSIONS_OFF_VARIABLE]: '1' };
}

/**
 * The same build with one worker and no engine sessions, for a run whose output says that a process of it was lost,
 * as the system does when memory runs out. Undefined when the output says something else. Stops the engine sessions
 * and tool JVMs the first run left behind.
 */
export function leanRerun(
  { args, environment }: GradleRun,
  output: string,
  { reportBase, budget, warn }: Noted,
): GradleRun | undefined {
  if (!PROCESS_LOST.test(output)) {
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
  return { args: leanArguments(args, budget), environment: leanEnvironment(environment) };
}
