import { AsyncLocalStorage } from 'node:async_hooks';
import type { Finding, RunNote } from '../../values/findings.mts';
import {
  type EngineNotice,
  engineFailureFindings,
  engineRunNotes,
  NO_ENGINE_REASON,
  type NoticeStep,
  noticeFor,
} from './engine-notices.mts';

type Scopes = AsyncLocalStorage<Map<string, EngineNotice>>;

const SCOPES_KEY = Symbol.for('nitpicker.engine-notice-scopes');

function isScopes(value: unknown): value is Scopes {
  return value instanceof AsyncLocalStorage;
}

function sharedScopes(): Scopes {
  const known: unknown = Reflect.get(globalThis, SCOPES_KEY);
  if (isScopes(known)) {
    return known;
  }
  const created: Scopes = new AsyncLocalStorage();
  Reflect.set(globalThis, SCOPES_KEY, created);
  return created;
}

const scopes = sharedScopes();

export function noteEngineNotice(notice: EngineNotice): void {
  const notices = scopes.getStore();
  const known = notices?.get(notice.step);
  if (notices !== undefined && (known === undefined || (notice.failed && !known.failed))) {
    notices.set(notice.step, notice);
  }
}

export function noteMissingEngine(step: NoticeStep, reason = NO_ENGINE_REASON): void {
  noteEngineNotice(noticeFor(step, reason));
}

type EngineEnd = { readonly status: number | undefined; readonly stderr: string };

export function noteFailedEngine(
  step: NoticeStep,
  command: string,
  { status, stderr }: EngineEnd,
): void {
  const detail = stderr.trim();
  const ended = `the engine failed: ${command} ended with status ${String(status)}`;
  noteEngineNotice(noticeFor(step, detail === '' ? ended : `${ended}: ${detail}`, true));
}

type Noticed<Value> = {
  readonly value: Value;
  readonly runNotes: readonly RunNote[];
  readonly failures: readonly Finding[];
};

export async function withEngineNotices<Value>(
  run: () => Promise<Value>,
  tool?: string,
): Promise<Noticed<Value>> {
  const notices = new Map<string, EngineNotice>();
  const value = await scopes.run(notices, run);
  const sorted = [...notices.values()]
    .map((notice) => (tool === undefined ? notice : { ...notice, tool }))
    .toSorted((left, right) => left.step.localeCompare(right.step));
  return { value, runNotes: engineRunNotes(sorted), failures: engineFailureFindings(sorted) };
}
