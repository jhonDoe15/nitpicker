import SNAPSHOT from './clippy-lints.json' with { type: 'json' };
import { fieldOf, listOf, textOf } from '../../../shared/values/readers.mts';

export const CLIPPY_LINTS_FILE = new URL('./clippy-lints.json', import.meta.url);

export const CLIPPY_GROUPS: readonly string[] = ['all', 'pedantic'];

export const PEDANTIC_OFF: Readonly<Record<string, string>> = {
  doc_markdown:
    'only asks for backticks around words in doc comments; it is about how docs render, not code',
  doc_comment_double_space_linebreaks:
    'only restates how a doc comment line break is written, which rustfmt and the doc renderer own',
  unnecessary_trailing_comma: 'a trailing comma is layout, and rustfmt owns layout',
  large_digit_groups: 'only restates how a number literal is grouped with underscores',
  unreadable_literal: 'only restates how a number literal is grouped with underscores',
  too_many_lines:
    "function size is nitpicker's own function-lines-limit, so clippy's longer limit would only repeat it",
};

export const RESTRICTION_ON: Readonly<Record<string, string>> = {
  let_underscore_must_use:
    '`let _ = value_that_must_be_used();` drops a result silently; handle it or say why with `.ok()`',
  unwrap_used:
    '`unwrap()` panics without saying why; return the error, or use `expect` only where a test may panic',
  expect_used:
    'production code returns errors instead of panicking; tests may panic, so tests are left alone',
  dbg_macro: '`dbg!` is a debugging aid that should not be committed',
  todo: '`todo!()` is unfinished code that panics when it runs',
  print_stdout:
    "printing belongs to a binary's entry point; library code returns values or logs through the caller",
  print_stderr:
    "printing belongs to a binary's entry point; library code returns errors or logs through the caller",
  mem_forget: '`mem::forget` leaks; use `ManuallyDrop` when skipping a destructor is the point',
  allow_attributes_without_reason:
    'an `#[allow]` must carry `reason = "..."` so the next reader knows why the lint is wrong here',
};

export const OUTSIDE_TESTS: readonly string[] = ['unwrap_used', 'expect_used'];

export const OUTSIDE_ENTRY_POINTS: readonly string[] = ['print_stdout', 'print_stderr'];

function flagName(lint: string): string {
  return `clippy::${lint}`;
}

export function clippyLintFlags(): string[] {
  return [
    ...CLIPPY_GROUPS.flatMap((group) => ['-W', flagName(group)]),
    ...Object.keys(PEDANTIC_OFF).flatMap((lint) => ['-A', flagName(lint)]),
    ...Object.keys(RESTRICTION_ON).flatMap((lint) => ['-W', flagName(lint)]),
  ];
}

const GROUPS: ReadonlyMap<string, string> = new Map(
  listOf(fieldOf(SNAPSHOT, 'lints')).map((lint) => [
    textOf(fieldOf(lint, 'name')),
    textOf(fieldOf(lint, 'group')),
  ]),
);

export function clippyGroups(): ReadonlyMap<string, string> {
  return GROUPS;
}

export function clippyGroupOf(lint: string): string | undefined {
  return clippyGroups().get(lint);
}
