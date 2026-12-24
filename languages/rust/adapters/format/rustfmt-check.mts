import path from 'node:path';
import { execute, failure } from '../execution/cargo-process.mts';
import { projectRelative } from '../execution/project-paths.mts';
import { formatAdvice } from '../../../../shared/messages/format/format-advice.mts';
import { RUST_FORMAT_TOOL } from '../../catalog/rust-config.mts';
import type { CargoWorkspace, FindingRow, RustContext } from '../rust-types.mts';

const RUSTFMT_RULE = 'cargo-fmt-failed';
const FORMAT_RULE = 'format';
const UNFORMATTED = 1;
const PARSE_ERROR = /^error(?:\[\w+\])?: .*\r?\n\s*--> .+\.rs:\d+/mu;

function wholeWorkspace(context: RustContext, workspace: CargoWorkspace): boolean {
  return path.resolve(workspace.workspaceRoot) === path.resolve(context.projectRoot);
}

/**
 * The project's files that rustfmt would change, with the project's own rustfmt.toml. A file
 * that does not parse is left to the build, which reports it as a compile error.
 */
export function unformattedFiles(context: RustContext, workspace: CargoWorkspace): string[] {
  return checkFormat(context, workspace).files;
}

export function checkFormat(
  context: RustContext,
  workspace: CargoWorkspace,
): { readonly files: string[]; readonly parseError: boolean } {
  const command = [
    'cargo',
    'fmt',
    ...(wholeWorkspace(context, workspace) ? ['--all'] : []),
    '--check',
    '--message-format',
    'short',
  ];
  const result = execute(context, command);
  const listed = result.stdout
    .split(/\r?\n/u)
    .map((line) => line.trim())
    .filter((line) => line !== '');
  const parseError = PARSE_ERROR.test(result.stderr);
  if (
    result.error !== undefined ||
    !(result.status === 0 || (result.status === UNFORMATTED && (listed.length > 0 || parseError)))
  ) {
    throw failure(context, { command, result, rule: RUSTFMT_RULE });
  }
  const files = [
    ...new Set(
      listed.flatMap(
        (file) =>
          projectRelative(context.projectRoot, path.resolve(context.projectRoot, file)) ?? [],
      ),
    ),
  ].toSorted();
  return { files, parseError };
}

const FORMAT_MESSAGE = [
  "File is not formatted with rustfmt, with the project's rustfmt.toml when it has one.",
  formatAdvice('rustfmt'),
].join(' ');

export function formatFindings(files: readonly string[]): FindingRow[] {
  return files.map((file) => ({
    tool: RUST_FORMAT_TOOL,
    rule: FORMAT_RULE,
    path: file,
    identity: FORMAT_RULE,
    message: FORMAT_MESSAGE,
    classification: 'enforceable',
  }));
}
