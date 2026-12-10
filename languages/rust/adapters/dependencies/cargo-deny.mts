import { existsSync, writeFileSync } from 'node:fs';
import path from 'node:path';
import { execute, failure } from '../execution/cargo-process.mts';
import { fieldOf, listOf, textOf } from '../../../../shared/values/readers.mts';
import type { CargoWorkspace, RustContext } from '../rust-types.mts';

export type DenyDiagnostic = {
  readonly code: string;
  readonly severity: string;
  readonly message: string;
  readonly advisory?: string | undefined;
  readonly crates: readonly { readonly name: string; readonly version: string }[];
};

const DENY_RULE = 'cargo-deny-failed';
const PROJECT_CONFIGS = ['deny.toml', '.deny.toml', '.cargo/deny.toml'];
const DEFAULT_CHECKS = ['advisories', 'bans', 'sources'];
const DEFAULT_CONFIG_FILE = 'nitpicker-deny.toml';

/**
 * The preset's cargo-deny config for a project without one: known advisories and yanked crates,
 * git and unknown registry sources, and two versions of one crate fail. Licenses are left to the
 * project's own config.
 */
export const DEFAULT_DENY_CONFIG = `[graph]
all-features = true

[advisories]
version = 2
yanked = "deny"

[bans]
multiple-versions = "deny"
wildcards = "allow"

[sources]
unknown-registry = "deny"
unknown-git = "deny"
`;

/** The project's own cargo-deny config, in the project folder or at the workspace root. */
export function projectDenyConfig(
  context: Pick<RustContext, 'projectRoot'>,
  workspace: Pick<CargoWorkspace, 'workspaceRoot'>,
): string | undefined {
  const folders = [...new Set([context.projectRoot, workspace.workspaceRoot])];
  return folders
    .flatMap((folder) => PROJECT_CONFIGS.map((file) => path.join(folder, file)))
    .find((file) => existsSync(file));
}

function denyCommand(context: RustContext, workspace: CargoWorkspace): string[] {
  const own = projectDenyConfig(context, workspace);
  const config = own ?? path.join(context.targetDirectory, DEFAULT_CONFIG_FILE);
  if (own === undefined) {
    writeFileSync(config, DEFAULT_DENY_CONFIG);
  }
  const wholeWorkspace =
    path.resolve(workspace.workspaceRoot) === path.resolve(context.projectRoot);
  return [
    'cargo',
    'deny',
    '--format',
    'json',
    '--color',
    'never',
    ...(wholeWorkspace ? ['--workspace'] : []),
    '--config',
    config,
    'check',
    ...(own === undefined ? DEFAULT_CHECKS : []),
  ];
}

function advisoryOf(fields: unknown): string | undefined {
  const id = fieldOf(fieldOf(fields, 'advisory'), 'id');
  return typeof id === 'string' && id !== '' ? id : undefined;
}

function jsonOf(line: string): unknown {
  try {
    return JSON.parse(line);
  } catch {
    return undefined;
  }
}

function diagnosticOf(line: string): DenyDiagnostic | undefined {
  const entry = jsonOf(line);
  if (fieldOf(entry, 'type') !== 'diagnostic') {
    return undefined;
  }
  const fields = fieldOf(entry, 'fields');
  return {
    code: textOf(fieldOf(fields, 'code')),
    severity: textOf(fieldOf(fields, 'severity')),
    message: textOf(fieldOf(fields, 'message')),
    advisory: advisoryOf(fields),
    crates: listOf(fieldOf(fields, 'graphs')).map((graph) => ({
      name: textOf(fieldOf(fieldOf(graph, 'Krate'), 'name')),
      version: textOf(fieldOf(fieldOf(graph, 'Krate'), 'version')),
    })),
  };
}

function hasSummary(output: string): boolean {
  return output.split(/\r?\n/u).some((line) => fieldOf(jsonOf(line), 'type') === 'summary');
}

/** The diagnostics of `cargo deny check`, from its JSON lines on stderr. */
export function parseDenyOutput(output: string): DenyDiagnostic[] {
  return output
    .split(/\r?\n/u)
    .map(diagnosticOf)
    .filter((diagnostic) => diagnostic !== undefined);
}

/** Runs cargo-deny with the project's config, or the preset's default one. */
export function cargoDeny(context: RustContext, workspace: CargoWorkspace): DenyDiagnostic[] {
  const command = denyCommand(context, workspace);
  const result = execute(context, command);
  if (result.error !== undefined || !hasSummary(result.stderr)) {
    throw failure(context, { command, result, rule: DENY_RULE });
  }
  return parseDenyOutput(result.stderr);
}
