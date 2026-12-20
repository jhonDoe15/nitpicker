import { spawn } from 'node:child_process';
import { createHash } from 'node:crypto';
import { existsSync, mkdirSync, mkdtempSync, readdirSync, rmSync, writeFileSync } from 'node:fs';
import path from 'node:path';
import { engineEnvironment } from '../../engine-environment.config.mts';
import { sleep, type EngineEnvironment } from '../../engine-run.mts';
import { definedEntries } from '../../../processes/environment.mts';
import { drawnItems } from '../../../traversal.mts';
import { attempt, valueOr } from '../../../values/attempt/attempt.mts';
import { fieldOf } from '../../../values/readers.mts';
import { buildWideArguments, type BuildWide } from '../module-settings.mts';
import { exportVariable } from './exported-variable.config.mts';
import { SESSION_STATS_VARIABLE, SESSIONS_VARIABLE } from './sessions-root.config.mts';

const SESSIONS_OFF = 'off';
const SESSION_FILE = 'session.json';
const FINISH_FILE = 'finish';
const FINISH_WAIT_MS = 60_000;
const POLL_MS = 50;
const INBOX_NAME_LENGTH = 16;

/** What a session is started with: the engine, its environment and the settings its requests share. */
export type SessionCall = {
  readonly binary: string;
  readonly environment: EngineEnvironment;
  readonly settings: BuildWide;
};
type SessionStart = (inbox: string, call: SessionCall) => void;
export type EngineSessions = { readonly root: string; readonly start: SessionStart };

function statsArguments(inbox: string, statsDirectory: string | undefined): string[] {
  if (statsDirectory === undefined || statsDirectory === '') {
    return [];
  }
  mkdirSync(statsDirectory, { recursive: true });
  return ['--debug', `build-stats=${path.join(statsDirectory, `${path.basename(inbox)}.jsonl`)}`];
}

/**
 * Starts `nitpicker-engine [settings] session --inbox <inbox>` in the background, in the caller's process group,
 * with the counters of `--debug build-stats` in `statsDirectory` when one is given. The session ends on its own
 * when it is told to finish, when its folder goes or when nothing arrives for its idle time.
 */
export function sessionProcess(statsDirectory: string | undefined): SessionStart {
  return (inbox, { binary, environment, settings }) => {
    const argumentList = [
      ...buildWideArguments(settings),
      ...statsArguments(inbox, statsDirectory),
      'session',
      '--inbox',
      inbox,
    ];
    const child = spawn(binary, argumentList, {
      env: definedEntries(environment),
      stdio: 'ignore',
      windowsHide: true,
    });
    child.on('error', () => undefined);
    child.unref();
  };
}

/** The sessions the environment names, started as `sessionProcess` starts them, or undefined when it names none. */
export function sessionsOf(
  environment: EngineEnvironment = engineEnvironment(),
  start: SessionStart = sessionProcess(environment[SESSION_STATS_VARIABLE]),
): EngineSessions | undefined {
  const root = environment[SESSIONS_VARIABLE];
  return root === undefined || root === '' || root === SESSIONS_OFF ? undefined : { root, start };
}

/**
 * The inbox of the session for `key` under `root`. The caller that creates the inbox folder starts the session
 * (creating a folder is atomic, so one caller wins); the others use the folder as it is, and `java-module
 * --session` serves a request in its own process while no session answers there. Undefined when `root` is gone.
 */
export function sessionFor(
  root: string,
  key: string,
  start: (inbox: string) => void,
): string | undefined {
  const name = createHash('sha256').update(key).digest('hex').slice(0, INBOX_NAME_LENGTH);
  const inbox = path.join(root, name);
  try {
    mkdirSync(inbox);
  } catch (error) {
    return fieldOf(error, 'code') === 'EEXIST' ? inbox : undefined;
  }
  attempt(() => {
    start(inbox);
  });
  return inbox;
}

/** The inbox for a group of calls: one session per engine, environment, settings and working folder. */
export function sessionInbox(sessions: EngineSessions, call: SessionCall): string | undefined {
  const key = JSON.stringify([call.binary, call.environment, call.settings, process.cwd()]);
  return sessionFor(sessions.root, key, (inbox) => {
    sessions.start(inbox, call);
  });
}

function inboxesUnder(root: string): string[] {
  return valueOr(
    () =>
      readdirSync(root, { withFileTypes: true })
        .filter((entry) => entry.isDirectory())
        .map((entry) => path.join(root, entry.name)),
    [],
  );
}

type FinishOptions = {
  readonly waitMs?: number | undefined;
  readonly pause?: ((milliseconds: number) => void) | undefined;
};

/** Tells every session under `root` to finish and waits, up to `waitMs`, until none of them is still announced. */
export function finishSessions(
  root: string,
  { waitMs = FINISH_WAIT_MS, pause = sleep }: FinishOptions = {},
): void {
  const inboxes = inboxesUnder(root);
  for (const inbox of inboxes) {
    attempt(() => {
      writeFileSync(path.join(inbox, FINISH_FILE), '');
    });
  }
  const deadline = Date.now() + waitMs;
  function nextPause(): number | undefined {
    const running = inboxes.some((inbox) => existsSync(path.join(inbox, SESSION_FILE)));
    return running && Date.now() < deadline ? POLL_MS : undefined;
  }
  for (const wait of drawnItems(nextPause)) {
    pause(wait);
  }
}

/**
 * Runs `body` with a fresh sessions folder under `parent` named in the process environment, so the engine calls of
 * the build it runs share one session per group of settings; then finishes the sessions and removes the folder. With
 * `NITPICKER_ENGINE_SESSIONS=off` the body runs without one and gets undefined.
 */
export function withEngineSessions<T>(parent: string, body: (root: string | undefined) => T): T {
  if (engineEnvironment()[SESSIONS_VARIABLE] === SESSIONS_OFF) {
    return body(undefined);
  }
  const root = mkdtempSync(path.join(parent, 'nitpicker-engine-sessions-'));
  const restore = exportVariable(SESSIONS_VARIABLE, root);
  try {
    return body(root);
  } finally {
    restore();
    finishSessions(root);
    rmSync(root, { recursive: true, force: true });
  }
}

/** `environment` with the sessions folder added, for a build tool that gets its own environment. */
export function withSessionRoot<E extends EngineEnvironment>(
  environment: E,
  root: string | undefined,
): E;
export function withSessionRoot<E extends EngineEnvironment>(
  environment: E | undefined,
  root: string | undefined,
): E | undefined;
export function withSessionRoot<E extends EngineEnvironment>(
  environment: E | undefined,
  root: string | undefined,
): E | undefined {
  return environment === undefined || root === undefined
    ? environment
    : { ...environment, [SESSIONS_VARIABLE]: root };
}

/** Runs `body` on `holder` with fresh engine sessions under `parent` added to the environment it carries. */
export function withSessionEnvironment<H extends { readonly environment: EngineEnvironment }, T>(
  holder: H,
  parent: string,
  body: (sessionHolder: H) => T,
): T {
  return withEngineSessions(parent, (root) =>
    body({ ...holder, environment: withSessionRoot(holder.environment, root) }),
  );
}
