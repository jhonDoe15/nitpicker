import path from 'node:path';
import { failure, run } from '../adapters/execution/cargo-process.mts';
import { readWorkspace } from '../adapters/execution/cargo-metadata.mts';
import { unformattedFiles } from '../adapters/format/rustfmt-check.mts';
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
const FORMATTER = 'rustfmt';
const FORMAT_FINDING = 'rustfmt/format';
const FORMAT_RULE = 'rustfmt-failed';
const SYNTAX_STATUS = 1;
const SYNTAX_ERROR = /^error(?:\[\w+\])?: .*\r?\n\s*--> /mu;
const DEFAULT_EDITION = '2015';

function rustSpawn(executeFixCommand: FixSettings['executeFixCommand']): Spawn {
  return fixSpawn({ operation: FIX_TOOL, executeFixCommand });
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
  const command = [FORMATTER, '--edition', editionOf(workspace, target), '--emit', 'stdout'];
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

function reportedFiles(
  context: RustContext,
  workspace: CargoWorkspace,
  files: readonly FixFile[],
): readonly FixFile[] {
  const reported = new Set(unformattedFiles(context, workspace));
  return files.filter(({ path: name }) => reported.has(name));
}

function formatChanged(
  settings: RustFixSettings,
  files: readonly FixFile[],
  mergeBaseSha: string | undefined,
): string[] {
  const context = createRustContext({
    projectRoot: settings.projectRoot,
    environment: settings.spawnEnvironment,
    spawn: rustSpawn(settings.executeFixCommand),
  });
  const workspace = readWorkspace(context);
  const outcome = rewriteFormatted({
    projectRoot: settings.projectRoot,
    repositoryRoot: settings.repositoryRoot,
    mergeBaseSha,
    files: settings.allFiles ? reportedFiles(context, workspace, files) : files,
    keepLineEndings: false,
    allFiles: settings.allFiles,
    format: rustFormatter(context, workspace),
    writer: settings.writer,
    tool: FORMATTER,
  });
  return formatNotes(FORMATTER, outcome);
}

function changedRustFiles(settings: RustFixSettings) {
  const excluded = excludedBy(textsOf(fieldOf(settings.headPolicy, 'exclude')));
  return collectFixFiles({
    ...settings,
    accepts: (name: string) => RUST_FILE.test(name) && !excluded(name),
  });
}

/** Formats the changed Rust files with rustfmt, the project's rustfmt.toml and each package's edition. */
export function fixRust(settings: RustFixSettings): FixOutcome {
  const { projectRoot, selectedRules } = settings;
  if (selectedRules.length > 0 && !selectedRules.includes(FORMAT_FINDING)) {
    return { fixedFiles: [], toolErrors: [], notes: [] };
  }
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
