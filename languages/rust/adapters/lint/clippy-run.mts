import path from 'node:path';
import { execute, failure } from '../execution/cargo-process.mts';
import { cargoDiagnostics } from './cargo-diagnostics.mts';
import { clippyLintFlags } from '../../catalog/clippy-lints.mts';
import type { CargoWorkspace, Diagnostic, RustContext } from '../rust-types.mts';

const CLIPPY_RULE = 'cargo-clippy-failed';
const BUILD_FAILED = 101;

function clippyCommand(context: RustContext, workspace: CargoWorkspace): string[] {
  const wholeWorkspace =
    path.resolve(workspace.workspaceRoot) === path.resolve(context.projectRoot);
  return [
    'cargo',
    'clippy',
    ...(wholeWorkspace ? ['--workspace'] : []),
    '--all-targets',
    '--keep-going',
    '--message-format=json',
    '--',
    ...clippyLintFlags(),
  ];
}

/**
 * Builds the project once with clippy: compile errors become build findings, and the lints of
 * rustc and of the preset's clippy set become lint findings.
 */
export function clippy(context: RustContext, workspace: CargoWorkspace): Diagnostic[] {
  const command = clippyCommand(context, workspace);
  const result = execute(context, command);
  const diagnostics = cargoDiagnostics(result.stdout, {
    workspaceRoot: workspace.workspaceRoot,
    projectRoot: context.projectRoot,
  });
  const built = result.status === 0;
  const failedWithErrors =
    result.status === BUILD_FAILED && diagnostics.some((diagnostic) => diagnostic.error);
  if (result.error !== undefined || !(built || failedWithErrors)) {
    throw failure(context, { command, result, rule: CLIPPY_RULE });
  }
  return diagnostics;
}
