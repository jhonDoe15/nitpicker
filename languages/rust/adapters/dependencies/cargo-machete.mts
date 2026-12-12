import path from 'node:path';
import { PACKAGE_RULE_IDS } from '../../../../shared/project-rules/hygiene-rules.mts';
import { execute, failure } from '../execution/cargo-process.mts';
import { projectRelative } from '../execution/project-paths.mts';
import { readManifestDependencies } from './manifest-lines.mts';
import type { FindingRow, RustContext } from '../rust-types.mts';

type Unused = { readonly manifest: string; readonly dependency: string };

const MACHETE_RULE = 'cargo-machete-failed';
const DEPENDENCIES_TOOL = 'dependencies';
const FOUND_UNUSED = 1;
const DONE = /^Done!$/mu;
const MANIFEST = /^\S+ -- (?<manifest>.+Cargo\.toml):$/u;
const LISTED = /^\t(?<dependency>\S+)$/u;

function groupOf(pattern: RegExp, line: string, name: string): string | undefined {
  return pattern.exec(line)?.groups?.[name];
}

function parseMacheteOutput(output: string): Unused[] {
  const unused: Unused[] = [];
  let manifest: string | undefined;
  for (const line of output.split(/\r?\n/u)) {
    const header = groupOf(MANIFEST, line, 'manifest');
    const dependency = groupOf(LISTED, line, 'dependency');
    if (header !== undefined) {
      manifest = header;
    } else if (dependency !== undefined && manifest !== undefined) {
      unused.push({ manifest, dependency });
    } else if (line.trim() === '') {
      manifest = undefined;
    }
  }
  return unused;
}

/** Runs cargo-machete over the project folder; it reads sources only and builds nothing. */
export function cargoMachete(context: RustContext): Unused[] {
  const command = ['cargo', 'machete', '--skip-target-dir', '.'];
  const result = execute(context, command);
  const finished =
    (result.status === 0 || result.status === FOUND_UNUSED) &&
    DONE.test(`${result.stdout}\n${result.stderr}`);
  if (result.error !== undefined || !finished) {
    throw failure(context, { command, result, rule: MACHETE_RULE });
  }
  return parseMacheteOutput(result.stdout);
}

/** An unused dependency is a dead-code finding on the line of the Cargo.toml that declares it. */
export function unusedDependencyFindings(
  projectRoot: string,
  unused: readonly Unused[],
): FindingRow[] {
  return unused.flatMap(({ manifest, dependency }) => {
    const absolute = path.resolve(projectRoot, manifest);
    const relative = projectRelative(projectRoot, absolute);
    if (relative === undefined) {
      return [];
    }
    const line = readManifestDependencies(absolute).get(dependency)?.line;
    return [
      {
        tool: DEPENDENCIES_TOOL,
        rule: PACKAGE_RULE_IDS.unusedDependency,
        path: relative,
        identity: `${PACKAGE_RULE_IDS.unusedDependency}:${relative}:${dependency}`,
        message: `${relative} declares ${dependency}, but no code of the package uses it. Remove it from Cargo.toml, or list it under [package.metadata.cargo-machete] ignored when it is used in a way the source does not show.`,
        classification: 'enforceable',
        ...(line === undefined ? {} : { location: { line } }),
      },
    ];
  });
}
