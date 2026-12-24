import { execute, failure } from '../execution/cargo-process.mts';
import { workspaceArguments } from '../execution/cargo-scope.mts';
import { COMPILE_ERROR_TOOL } from '../../../../shared/rules/finding-parts.mts';
import { cargoDiagnostics } from './cargo-diagnostics.mts';
import { clippyLintFlags } from '../../catalog/clippy-lints.mts';
import type { CargoWorkspace, Diagnostic, ProcessResult, RustContext } from '../rust-types.mts';

const CLIPPY_RULE = 'cargo-clippy-failed';
const BUILD_FAILED = 101;
const LINTS_NEVER_FAIL = ['--cap-lints', 'warn'];

type Build = {
  readonly command: readonly string[];
  readonly result: ProcessResult;
  readonly diagnostics: readonly Diagnostic[];
  readonly stoppedByLint: boolean;
};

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
    ...extraFlags,
  ];
  const result = execute(context, command);
  const { workspaceRoot } = workspace;
  const everywhere = cargoDiagnostics(result.stdout, { workspaceRoot, projectRoot: workspaceRoot });
  return {
    command,
    result,
    diagnostics: cargoDiagnostics(result.stdout, {
      workspaceRoot,
      projectRoot: context.projectRoot,
    }),
    stoppedByLint:
      result.status === BUILD_FAILED &&
      everywhere.some(({ error, tool }) => error && tool !== COMPILE_ERROR_TOOL),
  };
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
    checkFinished(context, first);
    return [...first.diagnostics];
  }
  const whole = build(context, workspace, LINTS_NEVER_FAIL);
  checkFinished(context, whole);
  return [...first.diagnostics, ...whole.diagnostics];
}
