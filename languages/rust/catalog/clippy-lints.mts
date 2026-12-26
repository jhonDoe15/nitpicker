import { spawnSync } from 'node:child_process';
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
  assert_is_empty:
    'its rewrite compares with `[] as [T; 0]`, which is harder to read than `is_empty()` and can name a type that is out of scope',
  must_use_candidate:
    'asks for an attribute on every small public getter; a dropped result of one is already dead code to the reader',
  similar_names:
    'most names that differ by a letter or two, such as `line` and `lint` or `owner` and `owned`, are the clearest names there are',
  cast_possible_truncation:
    'nearly every cast turns a length, an index or a number checked before into a smaller type, and `try_from` then adds an error that never happens',
  cast_sign_loss:
    'as `cast_possible_truncation`: the sign was checked before, or the cut is the point',
  cast_possible_wrap: 'as `cast_possible_truncation`: no length or index gets near the limit',
  cast_precision_loss:
    'a count becomes a float for a ratio or a time, where the lost digits do not matter',
  case_sensitive_file_extension_comparisons:
    'compilers match extensions such as `.rs` exactly, and the text is often no path at all',
  default_trait_access:
    '`Default::default()` is used where the field or parameter already names the type; writing it again only adds an import',
  verbose_bit_mask:
    '`flags & 0x0007 == 0` says it tests a mask; `trailing_zeros() >= 3` hides that',
  float_cmp:
    'nearly every comparison is exact on purpose: with a constant, or with a value that was assigned and not computed',
  format_collect: 'its rewrite is a `fold` with `write!`, three lines in place of one',
  struct_excessive_bools:
    'a record of independent facts needs one flag for each; the lint cannot tell flags that exclude each other from these',
};

export const TOO_NEW_TO_NAME: readonly string[] = ['assert_is_empty'];

export const RESTRICTION_ON: Readonly<Record<string, string>> = {
  let_underscore_must_use:
    '`let _ = value_that_must_be_used();` drops a result silently; handle it, or keep it with an exception that gives the reason',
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

export const RUSTC_ON: Readonly<Record<string, string>> = {
  unreachable_pub:
    'nothing outside the library can reach this item, so write `pub(crate)` or `pub(super)` and `pub` keeps meaning public API',
};

export const LIBRARY_ONLY: readonly string[] = ['unreachable_pub'];

export const OUTSIDE_TESTS: readonly string[] = ['unwrap_used', 'expect_used'];

export const OUTSIDE_ENTRY_POINTS: readonly string[] = ['print_stdout', 'print_stderr'];

function flagName(lint: string): string {
  return `clippy::${lint}`;
}

export function clippyLintFlags(): string[] {
  return [
    ...CLIPPY_GROUPS.flatMap((group) => ['-W', flagName(group)]),
    ...Object.keys(PEDANTIC_OFF)
      .filter((lint) => !TOO_NEW_TO_NAME.includes(lint))
      .flatMap((lint) => ['-A', flagName(lint)]),
    ...Object.keys(RESTRICTION_ON).flatMap((lint) => ['-W', flagName(lint)]),
    ...Object.keys(RUSTC_ON).flatMap((lint) => ['--force-warn', lint]),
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

type Lint = { readonly name: string; readonly group: string };

const LINT_LINE = /^\s*clippy::([a-z0-9-]+)\s+(?:allow|warn|deny)\s/u;
const GROUP_LINE = /^\s*clippy::([a-z]+)\s+(clippy::.+)$/u;
const VERSION = /^clippy (\S+)/u;
const COMBINED_GROUPS: readonly string[] = ['all', 'default'];
const RUN_TIMEOUT_MS = 120_000;

function snakeCase(name: string): string {
  return name.replaceAll('-', '_');
}

function groupsOf(lines: readonly string[]): Map<string, string> {
  const groups = new Map<string, string>();
  for (const line of lines) {
    const [, group = '', members = ''] = GROUP_LINE.exec(line) ?? [];
    if (group === '' || COMBINED_GROUPS.includes(group)) {
      continue;
    }
    for (const member of members.split(',')) {
      groups.set(snakeCase(member.trim().replace(/^clippy::/u, '')), group);
    }
  }
  return groups;
}

export function parseClippyHelp(help: string): Lint[] {
  const lines = help.split(/\r?\n/u);
  const groups = groupsOf(lines);
  return lines
    .flatMap((line) => {
      const [, name = ''] = LINT_LINE.exec(line) ?? [];
      return name === '' ? [] : [snakeCase(name)];
    })
    .map((name) => ({ name, group: groups.get(name) ?? 'unknown' }))
    .toSorted((left, right) => left.name.localeCompare(right.name));
}

export type CommandOutput = (program: string, args: readonly string[]) => string;

/** The stdout of a command that must exit 0. */
export function commandOutput(program: string, args: readonly string[]): string {
  const result = spawnSync(program, args, { encoding: 'utf8', timeout: RUN_TIMEOUT_MS });
  if (result.status !== 0) {
    throw new Error(`${program} ${args.join(' ')} failed: ${result.stderr}`);
  }
  return result.stdout;
}

/** The text of clippy-lints.json for the installed clippy: its version and each lint's group. */
export function clippyLintSnapshot(output: CommandOutput): string {
  const version = VERSION.exec(output('cargo', ['clippy', '--version']))?.[1] ?? 'unknown';
  const lints = parseClippyHelp(output('clippy-driver', ['rustc', '-W', 'help']));
  return `${JSON.stringify({ version, lints }, undefined, 2)}\n`;
}
