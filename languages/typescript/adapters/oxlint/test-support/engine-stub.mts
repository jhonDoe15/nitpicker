import { chmodSync, rmSync, writeFileSync } from 'node:fs';
import path from 'node:path';
import { afterAll } from 'vitest';
import { findEngine } from '../../../../../shared/engine/engine-binary.mts';
import { lintReport } from '../../../../../shared/engine/report/test-support/written-report.mts';
import type { Environment } from '../../../../../shared/processes/environment.mts';
import type { LintMessage } from '../plan/oxlint-shapes.mts';
import { oxlintCommand } from '../oxlint-process.mts';
import { lintWithOxlint } from '../oxlint-runner.mts';
import { planByOwnEngine } from './oxlint-project.mts';
import { oxlintOptions } from './oxlint-runs.mts';

const EXECUTABLE = 0o755;
const ASKS_FOR_POLICY = '[ "$1" = typescript-lint-policy ]';

type Recorded = { readonly argumentsFile: string; readonly listFile: string };

const REST_ON_STDIN = [
  'for last in "$@"; do :; done',
  'if [ "$last" = "--rest-on-stdin" ]; then',
  "  IFS='",
  "'",
  '  set -f',
  '  set -- "$@" $(cat)',
  '  unset IFS',
  'fi',
];

function forwardedOxlint(): string {
  const { command, prefix } = oxlintCommand(process.env);
  const run = [command, ...prefix].map((part) => JSON.stringify(part)).join(' ');
  return `if [ "$1" = oxlint ]; then shift; exec ${run} "$@"; fi`;
}

function recording(recorded: Recorded | undefined): string[] {
  if (recorded === undefined) {
    return [];
  }
  return [`echo "$@" > ${JSON.stringify(recorded.argumentsFile)}`];
}

const WITH_SETTINGS =
  'FILENAME == ARGV[1] { setting["#" (FNR - 1)] = $0; next } ' +
  '{ for (i = 3; i <= NF; i++) if ($i in setting) $i = setting[$i]; print }';

function listWithSettings(recorded: Recorded | undefined): string[] {
  return recorded === undefined
    ? []
    : [
        '  if [ "$1" = "--files" ]; then files="$2"; fi',
        '  if [ "$1" = "--settings" ]; then',
        `    awk -F '\\t' -v 'OFS=\\t' '${WITH_SETTINGS}' "$2" "$files" > ${JSON.stringify(recorded.listFile)}`,
        '  fi',
      ];
}

export function writeStubEngine(
  root: string,
  rows: readonly (readonly unknown[])[],
  recorded?: Recorded,
): string {
  const stub = path.join(root, 'stub-engine.sh');
  writeFileSync(
    stub,
    [
      '#!/bin/sh',
      `if ${ASKS_FOR_POLICY}; then exec ${JSON.stringify(findEngine(process.env) ?? 'false')} "$@"; fi`,
      forwardedOxlint(),
      ...REST_ON_STDIN,
      ...recording(recorded),
      'while [ $# -gt 0 ]; do',
      '  if [ "$1" = "--out" ]; then out="$2"; fi',
      ...listWithSettings(recorded),
      '  shift',
      'done',
      '[ -n "$out" ] || exit 0',
      'cat > "$out" <<\'ROWS\'',
      JSON.stringify(lintReport(rows)),
      'ROWS',
    ].join('\n'),
  );
  chmodSync(stub, EXECUTABLE);
  return stub;
}

/** An engine that fails every command but the linter's, which the lint itself runs on. */
export function writeFailingStubEngine(root: string): string {
  const stub = path.join(root, 'failing-engine.sh');
  writeFileSync(stub, ['#!/bin/sh', forwardedOxlint(), 'exit 1'].join('\n'));
  chmodSync(stub, EXECUTABLE);
  return stub;
}

export function removedAfterAll(root: string): void {
  afterAll(() => {
    rmSync(root, { recursive: true, force: true });
  });
}

export async function reportedLines(
  {
    root,
    patterns,
    engine,
    environment,
  }: { root: string; patterns: readonly string[]; engine: string; environment: Environment },
  line: (file: string, message: LintMessage) => string | undefined,
): Promise<string[]> {
  const options = oxlintOptions(root, patterns);
  const lintEnvironment = {
    ...environment,
    ...(engine === 'off' ? {} : { NITPICKER_ENGINE: engine }),
    NITPICKER_DIFF_ESLINT_POLICY_CONFIG: path.join(root, 'policy.mjs'),
    NITPICKER_DIFF_ESLINT_PROJECT_ROOT: root,
  };
  const results = await lintWithOxlint({
    options,
    projectConfigPath: undefined,
    environment: lintEnvironment,
    plan: planByOwnEngine(options, lintEnvironment),
    runEslintCli: () => Promise.resolve([]),
    ...(engine === 'off' ? { parityOracle: 'original-plugins' as const } : {}),
  });
  return results.flatMap(({ filePath, messages }) =>
    messages.flatMap((message) => line(path.basename(filePath), message) ?? []),
  );
}

export async function reportedRows(
  run: { root: string; patterns: readonly string[]; engine: string; environment: Environment },
  keep: (ruleId: string | undefined) => boolean,
): Promise<string[]> {
  const rows = await reportedLines(
    run,
    (file, { ruleId, line, column, endLine, endColumn, message }) =>
      keep(ruleId)
        ? [file, line, column, endLine, endColumn, ruleId, message].join(' | ')
        : undefined,
  );
  return rows.sort();
}

export function ruleOrParseError(
  rules: ReadonlySet<string>,
): (ruleId: string | undefined) => boolean {
  return (ruleId) => ruleId === undefined || rules.has(ruleId);
}
