import path from 'node:path';
import { formattedValue } from '../../../../../shared/rules/failing-tests/failing-tests.mts';

import type {
  FailureDetail,
  AssertionResult,
  PendingEntry,
  FileState,
  TestFailure,
  ResultData,
  ResultEvent,
  StderrEvent,
  ReporterEvent,
  NodeTestReport,
} from './node-test-report-types.mts';
import { appendAll } from '../../../../../shared/lists/lists.mts';

import { textOf } from '../../../../../shared/values/readers.mts';

const FAILED = 'failed';
const TEST_FAIL = 'test:fail';

const RESULT_EVENTS = new Set(['test:pass', TEST_FAIL]);
const CANCELLED_BY_PARENT = 'cancelledByParent';
const HOOK_FAILED = 'hookFailed';
const MAX_STDERR_LENGTH = 2000;

function fileState(files: Map<string, FileState>, file: string): FileState {
  const known = files.get(file);
  if (known !== undefined) {
    return known;
  }
  const created: FileState = { pending: [], loadFailures: [], stderr: '' };
  files.set(file, created);
  return created;
}

function messageOf(value: unknown): unknown {
  return (typeof value === 'object' || typeof value === 'function') &&
    value !== null &&
    'message' in value
    ? value.message
    : undefined;
}

function failureMessage(error: TestFailure | undefined): string {
  const cause = error?.cause;
  const message = cause instanceof Error ? cause.stack : (messageOf(cause) ?? error?.message);
  return typeof message === 'string' ? message : textOf(cause ?? error ?? FAILED);
}

function statusOf(failed: boolean, data: ResultData): AssertionResult['status'] {
  if (data.skip !== undefined || data.todo !== undefined) {
    return 'pending';
  }
  return failed ? FAILED : 'passed';
}

function failureValues(error: TestFailure | undefined): {
  failureDetails?: readonly FailureDetail[];
} {
  const cause = error?.cause;
  if (
    cause === null ||
    typeof cause !== 'object' ||
    !('expected' in cause) ||
    !('actual' in cause)
  ) {
    return {};
  }
  const values = { expected: formattedValue(cause.expected), actual: formattedValue(cause.actual) };
  return { failureDetails: [{ ...values, formatted: true }] };
}

function entryFor(type: ResultEvent['type'], data: ResultData): AssertionResult {
  const details = data.details ?? {};
  const failed = type === TEST_FAIL;
  return {
    fullName: data.name,
    title: data.name,
    status: statusOf(failed, data),
    failureMessages: failed ? [failureMessage(details.error)] : [],
    ...(failed ? failureValues(details.error) : {}),
    duration: details.duration_ms,
    location: { line: data.line, column: data.column },
  };
}

function prefixed(name: string, children: readonly PendingEntry[]): PendingEntry[] {
  return children.map((child) => ({
    ...child,
    entry: { ...child.entry, fullName: `${name} ${child.entry.fullName}` },
  }));
}

function withHookFailure(
  children: readonly PendingEntry[],
  error: TestFailure | undefined,
): readonly PendingEntry[] {
  if (error?.failureType !== HOOK_FAILED) {
    return children;
  }
  const message = `${String(error.message)}: ${failureMessage(error)}`;
  return children.map((child) =>
    child.cancelled
      ? { ...child, cancelled: false, entry: { ...child.entry, failureMessages: [message] } }
      : child,
  );
}

function isFileItself(data: ResultData): boolean {
  return (
    data.nesting === 0 &&
    data.file !== undefined &&
    path.resolve(data.name) === path.resolve(data.file)
  );
}

function liftedChildren(state: FileState, data: ResultData): PendingEntry[] {
  const firstChild = state.pending.findIndex(({ nesting }) => nesting > data.nesting);
  const children = firstChild === -1 ? [] : prefixed(data.name, state.pending.splice(firstChild));
  return withHookFailure(children, data.details?.error).map((child) => ({
    ...child,
    nesting: data.nesting,
  }));
}

function failureTypeOf(data: ResultData): unknown {
  return data.details?.error?.failureType;
}

function ownEntries(
  type: ResultEvent['type'],
  data: ResultData,
  hasChildren: boolean,
): PendingEntry[] {
  const isSuite = data.details?.type === 'suite';
  const subtestsOnly = failureTypeOf(data) === 'subtestsFailed';
  return isSuite || (hasChildren && (type === 'test:pass' || subtestsOnly))
    ? []
    : [
        {
          nesting: data.nesting,
          entry: entryFor(type, data),
          cancelled: failureTypeOf(data) === CANCELLED_BY_PARENT,
        },
      ];
}

function record(state: FileState, type: ResultEvent['type'], data: ResultData): void {
  if (isFileItself(data)) {
    if (type === TEST_FAIL) {
      state.loadFailures.push(failureMessage(data.details?.error));
    }
    return;
  }
  const lifted = liftedChildren(state, data);
  appendAll(state.pending, [...lifted, ...ownEntries(type, data, lifted.length > 0)]);
}

const ERROR_LINE = /^\w*Error\b/u;

function loadFailureMessage(state: FileState): string {
  const errorLine = state.stderr
    .split('\n')
    .map((line) => line.trim())
    .find((line) => ERROR_LINE.test(line));
  return [errorLine, ...state.loadFailures, state.stderr]
    .filter((part) => part !== undefined && part !== '')
    .join('\n');
}

function testResult(file: string, state: FileState): NodeTestReport['testResults'][number] {
  const assertionResults = state.pending.map(({ entry }) => entry);
  const loadFailed = state.loadFailures.length > 0;
  const failed = loadFailed || assertionResults.some(({ status }) => status === FAILED);
  return {
    name: file,
    status: failed ? FAILED : 'passed',
    message: loadFailed ? loadFailureMessage(state) : '',
    assertionResults,
  };
}

function isResultEvent(event: ReporterEvent): event is ResultEvent {
  return RESULT_EVENTS.has(event.type) && event.data !== undefined;
}

function isStderrEvent(event: ReporterEvent): event is StderrEvent {
  return event.type === 'test:stderr' && event.data !== undefined;
}

function collect(files: Map<string, FileState>, event: ReporterEvent): void {
  const file = event.data?.file;
  if (file === undefined) {
    return;
  }
  const state = fileState(files, path.resolve(file));
  if (isStderrEvent(event) && state.stderr.length < MAX_STDERR_LENGTH) {
    state.stderr = `${state.stderr}${String(event.data.message)}`.slice(0, MAX_STDERR_LENGTH);
  }
  if (isResultEvent(event)) {
    record(state, event.type, event.data);
  }
}

function reportOf(files: ReadonlyMap<string, FileState>): NodeTestReport {
  const testResults = [...files].map(([file, state]) => testResult(file, state));
  const assertions = testResults.flatMap(({ assertionResults }) => assertionResults);
  return {
    numTotalTests: assertions.length,
    numFailedTests: assertions.filter(({ status }) => status === FAILED).length,
    testResults,
  };
}

export function reportFromEvents(events: Iterable<ReporterEvent>): NodeTestReport {
  const files = new Map<string, FileState>();
  for (const event of events) {
    collect(files, event);
  }
  return reportOf(files);
}

export default async function* nodeTestReporter(
  source: AsyncIterable<ReporterEvent>,
): AsyncGenerator<string> {
  const files = new Map<string, FileState>();
  for await (const event of source) {
    collect(files, event);
  }
  yield `${JSON.stringify(reportOf(files))}\n`;
}
