import { type SpawnSyncReturns, spawnSync } from 'node:child_process';
import { mkdtempSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
import path from 'node:path';
import { resolveTool } from '../../../../../core/tooling/tool-resolution.mts';
import {
  trackTemporaryPath,
  untrackTemporaryPath,
} from '../../../../../core/tooling/temporary-files.mts';
import { appendAll } from '../../../../../shared/lists/lists.mts';
import { insideFolder } from '../../../../../shared/paths/contained-path.mts';
import { TOOL_RUN_CEILING_MS } from '../../../../../shared/processes/deadlines.mts';
import { describeProcessEnd } from '../../../../../shared/processes/process-failure.mts';
import { runTemporaryFolder } from '../../../../../shared/processes/run-folder/run-folder.mts';
import { unformattedFilesOf } from '../parallel-cli.mts';
import { argumentSlices } from './argument-slices.mts';

const MAX_OUTPUT_BYTES = 50 * 1024 * 1024;

type OxfmtFolder = { readonly directory: string; readonly configPath: string };

/** Gives `use` a folder for its oxfmt calls and removes it afterwards. */
export function withOxfmtFolder<Result>(
  config: string,
  use: (folder: OxfmtFolder) => Result,
): Result {
  const directory = trackTemporaryPath(
    mkdtempSync(path.join(runTemporaryFolder(), 'nitpicker-oxfmt-')),
  );
  try {
    const configPath = path.join(directory, 'oxfmtrc.json');
    writeFileSync(configPath, config);
    return use({ directory, configPath });
  } finally {
    rmSync(directory, { recursive: true, force: true });
    untrackTemporaryPath(directory);
  }
}

function runOxfmt(
  configPath: string,
  cwd: string,
  rest: readonly string[],
): SpawnSyncReturns<string> {
  const { binPath } = resolveTool('oxfmt', { bin: 'bin/oxfmt' });
  const options = ['-c', configPath, '--disable-nested-config', '--no-ignore'];
  return spawnSync(process.execPath, [binPath, ...options, ...rest], {
    cwd,
    encoding: 'utf8',
    maxBuffer: MAX_OUTPUT_BYTES,
    timeout: TOOL_RUN_CEILING_MS,
  });
}

/** The files that oxfmt would change, or nothing when it could not read one of them. */
export function filesOxfmtChanges(
  { configPath }: OxfmtFolder,
  projectRoot: string,
  files: readonly string[],
): string[] | undefined {
  const changed: string[] = [];
  for (const slice of argumentSlices(files)) {
    const listed = unformattedFilesOf(
      runOxfmt(configPath, projectRoot, ['--list-different', ...slice]),
    );
    if (listed === undefined) {
      return undefined;
    }
    appendAll(changed, listed);
  }
  return changed;
}

/** What oxfmt makes of each text, printed from copies; `files` says only which language each text is in. */
export function printedByOxfmt(
  { directory, configPath }: OxfmtFolder,
  files: readonly string[],
  texts: readonly string[],
): string[] {
  const copies = files.map((file, index) => `${String(index)}${path.extname(file)}`);
  const written = copies.map((copy) => insideFolder(directory, copy, 'copied file'));
  for (const [index, copy] of written.entries()) {
    writeFileSync(copy, texts[index] ?? '');
  }
  for (const slice of argumentSlices(copies)) {
    const result = runOxfmt(configPath, directory, slice);
    if (result.status !== 0) {
      throw new Error(describeProcessEnd('oxfmt', result));
    }
  }
  return written.map((copy) => readFileSync(copy, 'utf8'));
}
