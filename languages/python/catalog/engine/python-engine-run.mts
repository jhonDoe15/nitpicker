import { mkdtempSync, readFileSync, rmSync } from 'node:fs';
import path from 'node:path';
import { findEngine } from '../../../../shared/engine/engine-binary.mts';
import { runEngineSync } from '../../../../shared/engine/engine-run.mts';
import { writeLines } from '../../../../shared/filesystem.mts';
import type { Environment } from '../../../../shared/processes/environment.mts';
import { runTemporaryFolder } from '../../../../shared/processes/run-folder/run-folder.mts';
import { parseJson } from '../../../../shared/values/readers.mts';

export function runPythonEngine(
  root: string,
  files: readonly string[],
  environment: Environment,
): unknown {
  const binary = findEngine(environment);
  const folder = mkdtempSync(path.join(runTemporaryFolder(), 'nitpicker-python-'));
  try {
    const listing = path.join(folder, 'files.txt');
    const output = path.join(folder, 'report.json');
    writeLines(listing, files, (file) => file);
    const result = runEngineSync(['python', '--root', root, '--files', listing, '--out', output], {
      binary,
    });
    if (result.status !== 0) {
      throw new Error(`The Python engine failed: ${result.stderr}`);
    }
    return parseJson(readFileSync(output, 'utf8'));
  } finally {
    rmSync(folder, { recursive: true, force: true });
  }
}
