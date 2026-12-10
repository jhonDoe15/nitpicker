import path from 'node:path';
import { failure, run } from '../adapters/execution/cargo-process.mts';
import { readWorkspace } from '../adapters/execution/cargo-metadata.mts';
import { createRustContext } from '../adapters/rust-steps.mts';
import {
  attemptFixStep,
  collectFixFiles,
  containedPath,
  excludedBy,
  fixSpawn,
  formatNotes,
  linkNote,
  readBytes,
  rewriteFormatted,
  rewrittenPaths,
} from '../../../core/fix/typed/views/fix-views.mts';
import { fieldOf, textsOf } from '../../../shared/values/readers.mts';
import type { Environment } from '../../../shared/processes/environment.mts';
import type { FixFile, FixOutcome, FixSettings } from '../../../core/fix/typed/fix-types.mts';
import type { CargoWorkspace, RustContext, Spawn } from '../adapters/rust-types.mts';

type RustFixSettings = FixSettings & { readonly spawnEnvironment?: Environment | undefined };

const RUST_FILE = /\.rs$/u;
const FIX_TOOL = 'rust-format-fix';
const FORMAT_RULE = 'rustfmt-failed';
const SYNTAX_STATUS = 1;
const SYNTAX_ERROR = /^error(?:\[\w+\])?: .*\r?\n\s*--> /mu;
const DEFAULT_EDITION = '2015';

function isSpawn(value: unknown): value is Spawn {
  return typeof value === 'function';
}

function rustSpawn(executeFixCommand: FixSettings['executeFixCommand']): Spawn {
  const spawn = fixSpawn({ operation: FIX_TOOL, executeFixCommand });
  if (!isSpawn(spawn)) {
    throw new TypeError('fixSpawn did not return a spawn function');
  }
  return spawn;
}

/** The edition of the package whose folder holds the file most closely. */
export function editionOf(workspace: CargoWorkspace, file: string): string {
  const owners = workspace.packages
    .map((entry) => ({ folder: path.dirname(entry.manifestPath), edition: entry.edition }))
    .filter(({ folder }) => !path.relative(folder, file).startsWith('..'))
    .toSorted((left, right) => right.folder.length - left.folder.length);
  return owners[0]?.edition ?? DEFAULT_EDITION;
}

function formatted(
  context: RustContext,
  workspace: CargoWorkspace,
  { file, source }: { file: string; source: string },
): string | undefined {
  const target = containedPath(context.projectRoot, file);
  const command = ['rustfmt', '--edition', editionOf(workspace, target), '--emit', 'stdout'];
  const result = run(context, command, {
    rule: FORMAT_RULE,
    accepted: [0, SYNTAX_STATUS],
    input: source,
    cwd: path.dirname(target),
  });
  if (result.status === 0) {
    return result.stdout;
  }
  if (SYNTAX_ERROR.test(result.stderr)) {
    return undefined;
  }
  throw failure(context, { command, result, rule: FORMAT_RULE });
}

function rustFormatter(context: RustContext, workspace: CargoWorkspace) {
  return function format(sources: Iterable<readonly [string, string]>) {
    const done = new Map<string, string>();
    const unformattable: string[] = [];
    for (const [file, source] of sources) {
      const text = formatted(context, workspace, { file, source });
      if (text === undefined) {
        unformattable.push(file);
      } else {
        done.set(file, text);
      }
    }
    return { formatted: done, unformattable };
  };
}

function formatChanged(
  settings: RustFixSettings,
  files: readonly FixFile[],
  mergeBaseSha: string | undefined,
): string[] {
  const context = createRustContext({
    projectRoot: settings.projectRoot,
    environment: settings.spawnEnvironment ?? {},
    spawn: rustSpawn(settings.executeFixCommand),
  });
  const outcome = rewriteFormatted({
    projectRoot: settings.projectRoot,
    repositoryRoot: settings.repositoryRoot,
    mergeBaseSha,
    files,
    keepLineEndings: false,
    allFiles: false,
    format: rustFormatter(context, readWorkspace(context)),
  });
  return formatNotes('rustfmt', outcome);
}

function changedRustFiles(settings: RustFixSettings) {
  const excluded = excludedBy(textsOf(fieldOf(settings.headPolicy ?? {}, 'exclude')));
  return collectFixFiles({
    ...settings,
    allFiles: false,
    accepts: (name: string) => RUST_FILE.test(name) && !excluded(name),
  });
}

/** Formats the changed Rust files with rustfmt, the project's rustfmt.toml and each package's edition. */
export function fixRust(settings: RustFixSettings): FixOutcome {
  const { projectRoot } = settings;
  const { comparison, files, links } = changedRustFiles(settings);
  if (files.length === 0) {
    return { fixedFiles: [], toolErrors: [], notes: linkNote(links) };
  }
  const before = readBytes(projectRoot, files);
  const { toolErrors, notes } = attemptFixStep(FIX_TOOL, () =>
    formatChanged(settings, files, comparison.mergeBaseSha),
  );
  return {
    fixedFiles: rewrittenPaths(projectRoot, files, before),
    toolErrors,
    notes: [...notes, ...linkNote(links)],
  };
}
