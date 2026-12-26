import {
  RULE_CRASHED_RULE,
  TESTS_BASE_NOT_RUN_RULE,
  TESTS_TIMED_OUT_RULE,
} from '../../../../shared/rules/finding-parts.mts';
import { NOT_CHECKED_PREFIX, RUN_NOTE_RULE } from '../../comparison/run-notes/run-notes.mts';
import {
  NO_ENGINE_REASON,
  uncheckedWithoutEngine,
} from '../../../../shared/engine/notices/engine-notices.mts';
import type { ReportEntry } from '../../../../shared/values/findings.mts';
import { textOf } from '../../../../shared/values/readers.mts';

const CONTINUATION_INDENT = '  ';
const NOT_TEST_NOTES: readonly unknown[] = ['tests-removed', RUN_NOTE_RULE, RULE_CRASHED_RULE];

export function noteText(note: ReportEntry): string {
  const [first = '', ...rest] = textOf(note.message).split('\n');
  return [
    `${textOf(note.tool)} (${textOf(note.snapshot)}): ${first}`,
    ...rest.map((line) => `${CONTINUATION_INDENT}${line}`),
  ].join('\n');
}

export function noteSectionLines(notes: readonly ReportEntry[] = []): string[] {
  if (notes.length === 0) {
    return [];
  }
  return ['', 'Notes:', ...notes.flatMap((note) => noteText(note).split('\n'))];
}

const UNKNOWN_ON_BASE = [
  'Coverage, CRAP, mutation, slow-test and test-console results are unknown there,',
  'so only added files and edited lines are judged on them.',
].join(' ');

function outcomeOf(failed: readonly ReportEntry[]): string {
  if (failed.every(({ rule }) => rule === TESTS_BASE_NOT_RUN_RULE)) {
    return 'were not run';
  }
  const timedOut = failed.filter(({ rule }) => rule === TESTS_TIMED_OUT_RULE).length;
  if (timedOut === 0) {
    return 'fail';
  }
  return timedOut === failed.length ? 'did not finish' : 'fail or did not finish';
}

function runNoteMessages(notes: readonly ReportEntry[]): string[] {
  const messages = notes
    .filter(({ rule }) => rule === RUN_NOTE_RULE)
    .map(({ message }) => textOf(message));
  return [...new Set(messages)];
}

export function withoutEngineLines(notes: readonly ReportEntry[] = []): string[] {
  const unchecked = runNoteMessages(notes)
    .map(uncheckedWithoutEngine)
    .filter((name) => name !== undefined)
    .map((name) => name.replace(/^[A-Z](?=[a-z])/u, (first) => first.toLowerCase()));
  return unchecked.length === 0
    ? []
    : [`${NOT_CHECKED_PREFIX}${[...new Set(unchecked)].join('; ')}, because ${NO_ENGINE_REASON}.`];
}

function notCheckedLines(notes: readonly ReportEntry[]): string[] {
  return [
    ...runNoteMessages(notes).filter((message) => message.startsWith(NOT_CHECKED_PREFIX)),
    ...withoutEngineLines(notes),
  ];
}

function failedBaseLines(notes: readonly ReportEntry[]): string[] {
  const failed = notes.filter(({ rule }) => !NOT_TEST_NOTES.includes(rule));
  if (failed.length === 0) {
    return [];
  }
  const tools = [...new Set(failed.map(({ tool }) => tool))].join(', ');
  const removed = notes.find(({ rule }) => rule === 'tests-removed');
  return [
    `Note: the project's tests ${outcomeOf(failed)} on the base (${tools}).`,
    removed === undefined ? UNKNOWN_ON_BASE : textOf(removed.message),
  ];
}

export function noteSummaryLines(notes: readonly ReportEntry[] = []): string[] {
  return [...notCheckedLines(notes), ...failedBaseLines(notes)];
}
