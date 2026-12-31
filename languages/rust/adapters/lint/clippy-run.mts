import { createHash } from 'node:crypto';
import path from 'node:path';
import { projectRelative } from '../execution/project-paths.mts';
import { execute, failure } from '../execution/cargo-process.mts';
import { workspaceArguments } from '../execution/cargo-scope.mts';
import { COMPILE_ERROR_TOOL } from '../../../../shared/rules/finding-parts.mts';
import { cargoDiagnostics } from './cargo-diagnostics.mts';
import { clippyLintFlags, TOO_NEW_TO_NAME } from '../../catalog/clippy-lints.mts';
import { sharedInvocation, type Invocation } from './shared/shared-run.mts';
import type { CargoWorkspace, Diagnostic, ProcessResult, RustContext } from '../rust-types.mts';

const MANIFEST = 'Cargo.toml';
const CLIPPY = 'clippy';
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

function checkoutFlags({ workspaceRoot }: CargoWorkspace): string[] {
  const name = createHash('sha256').update(workspaceRoot).digest('hex');
  return ['--cfg', `nitpicker_checkout="${name}"`];
}

function build(
  context: RustContext,
  workspace: CargoWorkspace,
  { invocation, extraFlags = [] }: { invocation: Invocation; extraFlags?: readonly string[] },
): Build {
  const command = [
    'cargo',
    'clippy',
    ...invocation.selection,
    '--all-targets',
    '--keep-going',
    '--message-format=json',
    '--',
    ...clippyLintFlags(),
    ...checkoutFlags(workspace),
    ...extraFlags,
  ];
  const result = invocation.execute(command);
  const { workspaceRoot } = workspace;
  const everywhere = cargoDiagnostics(result.stdout, { workspaceRoot, projectRoot: workspaceRoot });
  const { projectRoot } = context;
  return {
    command,
    result,
    diagnostics: cargoDiagnostics(
      result.stdout,
      { workspaceRoot, projectRoot },
      invocation.compiles,
    ).filter(({ tool, rule }) => !(tool === CLIPPY && TOO_NEW_TO_NAME.includes(rule))),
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

function shared(context: RustContext, workspace: CargoWorkspace): Diagnostic[] | undefined {
  const invocation = sharedInvocation(context, workspace);
  if (invocation === undefined) {
    return undefined;
  }
  const { result, diagnostics } = build(context, workspace, { invocation });
  const complete =
    result.status === 0 ||
    (result.status === BUILD_FAILED && !invocation.blocks(result.stderr, result.stdout));
  return complete ? [...diagnostics] : undefined;
}

function alone(context: RustContext, workspace: CargoWorkspace): Diagnostic[] {
  const invocation = {
    selection: workspaceArguments(context, workspace),
    execute: (command: readonly string[]) => execute(context, command),
  };
  const first = build(context, workspace, { invocation });
  if (!first.stoppedByLint) {
    return finished(context, first);
  }
  const whole = build(context, workspace, { invocation, extraFlags: LINTS_NEVER_FAIL });
  return [...first.diagnostics, ...finished(context, whole)];
}

export function clippy(context: RustContext, workspace: CargoWorkspace): Diagnostic[] {
  return shared(context, workspace) ?? alone(context, workspace);
}
