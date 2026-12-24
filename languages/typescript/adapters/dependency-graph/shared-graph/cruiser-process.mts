import { mkdtempSync, rmSync, writeFileSync } from 'node:fs';
import path from 'node:path';
import { pathToFileURL } from 'node:url';
import { runTemporaryFolder } from '../../../../../shared/processes/run-folder/run-folder.mts';
import {
  checkoutModulePath,
  checkoutModuleUrl,
} from '../../../../../shared/paths/checkout-module.mts';
import { fieldsOf } from '../../../../../shared/values/readers.mts';
import { seedRepositoryTree } from '../../../../../shared/project-files/project-files.mts';
import {
  trackTemporaryPath,
  untrackTemporaryPath,
} from '../../../../../core/tooling/temporary-files.mts';

export type SkippedFile = { readonly file: string; readonly reason: string };
type TextOutput = { write(text: string): unknown };
type ParsedLine =
  { readonly kind: 'parsed'; readonly value: unknown } | { readonly kind: 'malformed-json' };

export const STDERR_OUTPUT: TextOutput = {
  write(text: string): void {
    process.stderr.write(text);
  },
};

export const SKIPPED_FILE_MARKER = 'nitpicker-dependency-cruiser-skipped-file ';

export const REGISTER_HOOKS = checkoutModuleUrl(
  pathToFileURL(path.join(import.meta.dirname, '..', 'cruiser-hooks', 'register.mjs')),
).href;

export const GRAPH_ENTRY = checkoutModulePath(
  path.join(import.meta.dirname, '../graph-entry/graph-entry.mjs'),
);

export type GraphEntryRequest = {
  readonly cruiser: string;
  readonly projectRoot: string;
  readonly patterns: readonly string[];
  readonly config: string;
  readonly exclude?: string | undefined;
  readonly includeOnly?: string | undefined;
};

export function cruiserNodeArguments(): string[] {
  return ['--import', REGISTER_HOOKS];
}

function writtenRequest(request: GraphEntryRequest, directory: string): string {
  const treeSeed = path.join(directory, 'tree.jsonl');
  const seeded = Object.keys(seedRepositoryTree(request.projectRoot, treeSeed)).length > 0;
  const requestFile = path.join(directory, 'request.json');
  writeFileSync(requestFile, JSON.stringify({ ...request, ...(seeded ? { treeSeed } : {}) }));
  return requestFile;
}

function requestDirectory(): string {
  return trackTemporaryPath(mkdtempSync(path.join(runTemporaryFolder(), 'nitpicker-graph-')));
}

function removeRequestDirectory(directory: string): void {
  rmSync(directory, { recursive: true, force: true });
  untrackTemporaryPath(directory);
}

export function withGraphRequest<Result>(
  request: GraphEntryRequest,
  run: (spawnArguments: string[]) => Result,
): Result {
  const directory = requestDirectory();
  try {
    return run([...cruiserNodeArguments(), GRAPH_ENTRY, writtenRequest(request, directory)]);
  } finally {
    removeRequestDirectory(directory);
  }
}

export async function withGraphRequestFile<Result>(
  request: GraphEntryRequest,
  run: (requestFile: string) => Promise<Result>,
): Promise<Result> {
  const directory = requestDirectory();
  try {
    return await run(writtenRequest(request, directory));
  } finally {
    removeRequestDirectory(directory);
  }
}

function parsedLine(text: string): ParsedLine {
  try {
    return { kind: 'parsed', value: JSON.parse(text) };
  } catch {
    return { kind: 'malformed-json' };
  }
}

function skippedFileOf(line: string): SkippedFile[] {
  if (!line.startsWith(SKIPPED_FILE_MARKER)) {
    return [];
  }
  const parsed = parsedLine(line.slice(SKIPPED_FILE_MARKER.length));
  if (parsed.kind === 'malformed-json') {
    return [];
  }
  const { file, reason } = fieldsOf(parsed.value);
  return typeof file === 'string' && typeof reason === 'string' ? [{ file, reason }] : [];
}

export function skippedFiles(stderr: string): SkippedFile[] {
  return stderr.split(/\r?\n/u).flatMap(skippedFileOf);
}

const LISTED_SKIPPED_FILES = 20;

function skippedFileWarning({ file, reason }: SkippedFile): string {
  return `dependency-cruiser could not read ${file}, so the dependency graph leaves out its imports: ${reason}\n`;
}

export function reportSkippedFiles(
  stderr: string,
  moduleCount: () => number,
  output: TextOutput = STDERR_OUTPUT,
): void {
  const skipped = skippedFiles(stderr);
  const [first] = skipped;
  if (first === undefined) {
    return;
  }
  const modules = moduleCount();
  if (skipped.length * 2 > modules) {
    throw new Error(
      `dependency-cruiser could not read ${String(skipped.length)} of ${String(modules)} files; ` +
        `the first, ${first.file}: ${first.reason}`,
    );
  }
  for (const file of skipped.slice(0, LISTED_SKIPPED_FILES)) {
    output.write(skippedFileWarning(file));
  }
  if (skipped.length > LISTED_SKIPPED_FILES) {
    output.write(
      `dependency-cruiser could not read ${String(skipped.length - LISTED_SKIPPED_FILES)} more files\n`,
    );
  }
}
