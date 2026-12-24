import { createHash } from 'node:crypto';
import path from 'node:path';
import { projectRelative } from '../execution/project-paths.mts';
import { execute, failure } from '../execution/cargo-process.mts';
import { workspaceArguments } from '../execution/cargo-scope.mts';
import { COMPILE_ERROR_TOOL } from '../../../../shared/rules/finding-parts.mts';
import { cargoDiagnostics } from './cargo-diagnostics.mts';
import { clippyLintFlags } from '../../catalog/clippy-lints.mts';
import type { CargoWorkspace, Diagnostic, ProcessResult, RustContext } from '../rust-types.mts';

const MANIFEST = 'Cargo.toml';
const CLIPPY_RULE = 'cargo-clippy-failed';
const BUILD_FAILED = 101;
const LINTS_NEVER_FAIL = ['--cap-lints', 'warn'];

type Build = {
  readonly command: readonly string[];
  readonly result: ProcessResult;
  readonly diagnostics: readonly Diagnostic[];
  readonly brokenElsewhere?: Diagnostic | undefined;
  readonly stoppedByLint: boolean;
};

/**
 * Cargo takes a member for fresh by file times, so a run that waited for another checkout of the
 * project to build would get the diagnostics of that one. Clippy's arguments are part of what cargo
 * compares, for the workspace members only, so naming the checkout in them builds the members again
 * and keeps the dependencies.
 */
function checkoutFlags({ workspaceRoot }: CargoWorkspace): string[] {
  const name = createHash('sha256').update(workspaceRoot).digest('hex');
  return ['--cfg', `nitpicker_checkout="${name}"`];
}

function build(
  context: RustContext,
  workspace: CargoWorkspace,
  extraFlags: readonly string[] = [],
): Build {
  const command = [
    'cargo',
    'clippy',
    ...workspaceArguments(context, workspace),
    '--all-targets',
    '--keep-going',
    '--message-format=json',
    '--',
    ...clippyLintFlags(),
    ...checkoutFlags(workspace),
    ...extraFlags,
  ];
  const result = execute(context, command);
  const { workspaceRoot } = workspace;
  const everywhere = cargoDiagnostics(result.stdout, { workspaceRoot, projectRoot: workspaceRoot });
  const { projectRoot } = context;
  return {
    command,
    result,
    diagnostics: cargoDiagnostics(result.stdout, { workspaceRoot, projectRoot }),
    brokenElsewhere: everywhere.find(
      ({ tool, file }) =>
        tool === COMPILE_ERROR_TOOL &&
        projectRelative(projectRoot, path.join(workspaceRoot, file)) === undefined,
    ),
    stoppedByLint:
      result.status === BUILD_FAILED &&
      everywhere.some(({ error, tool }) => error && tool !== COMPILE_ERROR_TOOL),
  };
}

function notChecked({ tool, rule, file, line, message }: Diagnostic): Diagnostic {
  return {
    tool,
    rule,
    file: MANIFEST,
    line: 1,
    message: `A package this one builds on does not compile, so clippy could not check this one in full: ${file}:${String(line)}: ${message}`,
    error: true,
  };
}

function finished(context: RustContext, built: Build): Diagnostic[] {
  const { result, diagnostics, brokenElsewhere } = built;
  if (result.status === BUILD_FAILED && brokenElsewhere !== undefined) {
    return [...diagnostics, notChecked(brokenElsewhere)];
  }
  checkFinished(context, built);
  return [...diagnostics];
}

function checkFinished(context: RustContext, { command, result, diagnostics }: Build): void {
  const failedWithErrors =
    result.status === BUILD_FAILED && diagnostics.some((diagnostic) => diagnostic.error);
  if (result.error !== undefined || !(result.status === 0 || failedWithErrors)) {
    throw failure(context, { command, result, rule: CLIPPY_RULE });
  }
}

export function clippy(context: RustContext, workspace: CargoWorkspace): Diagnostic[] {
  const first = build(context, workspace);
  if (!first.stoppedByLint) {
    return finished(context, first);
  }
  const whole = build(context, workspace, LINTS_NEVER_FAIL);
  return [...first.diagnostics, ...finished(context, whole)];
}
