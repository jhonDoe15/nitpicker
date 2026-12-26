import { AsyncLocalStorage } from 'node:async_hooks';
import type { Finding, OpenFinding, RunNote } from '../../values/findings.mts';
import { listOf } from '../../values/readers.mts';
import {
  type EngineNotice,
  engineFailureFindings,
  engineNoticeMessage,
  engineRunNotes,
  NO_ENGINE_REASON,
  type NoticeStep,
  noticeFor,
  storedNoticeOf,
} from './engine-notices.mts';
import { logNotice } from './crashes/crash-log.mts';

type Scopes = AsyncLocalStorage<Map<string, EngineNotice>>;

const SCOPES_KEY = Symbol.for('nitpicker.engine-notice-scopes');

const WARNED_KEY = Symbol.for('nitpicker.engine-notice-warned-steps');

function isScopes(value: unknown): value is Scopes {
  return value instanceof AsyncLocalStorage;
}

function isStepSet(value: unknown): value is Set<string> {
  return value instanceof Set;
}

function sharedValue<Value>(
  key: symbol,
  isValue: (value: unknown) => value is Value,
  create: () => Value,
): Value {
  const known: unknown = Reflect.get(globalThis, key);
  if (isValue(known)) {
    return known;
  }
  const created = create();
  Reflect.set(globalThis, key, created);
  return created;
}

const scopes = sharedValue<Scopes>(SCOPES_KEY, isScopes, () => new AsyncLocalStorage());

export const UNANSWERED: unique symbol = Symbol('the engine did not answer');

export function isUnanswered(value: unknown): value is typeof UNANSWERED {
  return value === UNANSWERED;
}

function warnOutsideScope(notice: EngineNotice): void {
  if (logNotice(notice)) {
    return;
  }
  const warned = sharedValue(WARNED_KEY, isStepSet, () => new Set<string>());
  if (!warned.has(notice.step)) {
    warned.add(notice.step);
    process.emitWarning(engineNoticeMessage(notice));
  }
}

export function noteEngineNotice(notice: EngineNotice): void {
  const notices = scopes.getStore();
  if (notices === undefined) {
    warnOutsideScope(notice);
    return;
  }
  const known = notices.get(notice.step);
  if (known === undefined || (notice.failed && !known.failed)) {
    notices.set(notice.step, notice);
  }
}

export function noteStoredNotices(stored: unknown): void {
  for (const entry of listOf(stored)) {
    const notice = storedNoticeOf(entry);
    if (notice !== undefined) {
      noteEngineNotice(notice);
    }
  }
}

export function noteMissingEngine(step: NoticeStep, reason = NO_ENGINE_REASON): void {
  noteEngineNotice(noticeFor(step, reason));
}

export function noteEngineFailure(step: NoticeStep, reason: string): void {
  noteEngineNotice(noticeFor(step, reason, true));
}

const SAID_LIMIT = 2000;

type EngineEnd = { readonly status: number | undefined; readonly stderr: string };

export function noteFailedEngine(
  step: NoticeStep,
  command: string,
  { status, stderr }: EngineEnd,
): void {
  const detail = stderr.trim().slice(-SAID_LIMIT);
  const how =
    status === undefined ? 'ended without a status' : `ended with status ${String(status)}`;
  const ended = `the engine failed: ${command} ${how}`;
  noteEngineNotice(noticeFor(step, detail === '' ? ended : `${ended}: ${detail}`, true));
}

type Noticed<Value> = {
  readonly value: Value;
  readonly runNotes: readonly RunNote[];
  readonly failures: readonly Finding[];
};

function noticed<Value>(
  value: Value,
  notices: ReadonlyMap<string, EngineNotice>,
  tool: string | undefined,
): Noticed<Value> {
  const sorted = [...notices.values()]
    .map((notice) => (tool === undefined ? notice : { ...notice, tool }))
    .toSorted((left, right) => left.step.localeCompare(right.step));
  return { value, runNotes: engineRunNotes(sorted), failures: engineFailureFindings(sorted) };
}

export async function withEngineNotices<Value>(
  run: () => Promise<Value>,
  tool?: string,
): Promise<Noticed<Value>> {
  const notices = new Map<string, EngineNotice>();
  return noticed(await scopes.run(notices, run), notices, tool);
}

export function collectEngineNotices<Value>(run: () => Value): {
  readonly value: Value;
  readonly notices: readonly EngineNotice[];
} {
  const notices = new Map<string, EngineNotice>();
  const value = scopes.run(notices, run);
  return { value, notices: [...notices.values()] };
}

export function withEngineNoticesSync<Value>(run: () => Value, tool?: string): Noticed<Value> {
  const notices = new Map<string, EngineNotice>();
  return noticed(scopes.run(notices, run), notices, tool);
}

type RunnerReport<Row> = {
  readonly findings: readonly Row[];
  readonly runNotes?: readonly RunNote[];
};

/** A runner's report with what the engine did not check: run notes, and tool errors when it failed. */
export function reportWithEngineNotices<Row = OpenFinding>(
  tool: string,
  run: () => RunnerReport<Row>,
): RunnerReport<Finding | Row> {
  const { value, runNotes, failures } = withEngineNoticesSync(run, tool);
  return {
    ...value,
    findings: [...value.findings, ...failures],
    ...(runNotes.length === 0 ? {} : { runNotes }),
  };
}
