import { existsSync, mkdtempSync } from 'node:fs';
import { tmpdir } from 'node:os';
import path from 'node:path';
import { removeQuietly } from '../../../builds/cleanup/remove-quietly.mts';
import { findEngine } from '../../../../../shared/engine/engine-binary.mts';
import {
  type EngineEnvironment,
  type EngineHooks,
  runEngineSync,
} from '../../../../../shared/engine/engine-run.mts';
import { readJson } from '../../../../../shared/hygiene/files/known-files.mts';
import { writeLines } from '../../../../../shared/filesystem.mts';

export type EngineFactsRequest = {
  readonly projectRoot: string;
  readonly files: readonly string[];
  readonly environment: EngineEnvironment;
};

export function engineFacts(
  command: readonly string[],
  { projectRoot, files, environment }: EngineFactsRequest,
  { run = (argumentList, options) => runEngineSync(argumentList, options) }: EngineHooks = {},
): unknown {
  const binary = findEngine(environment);
  if (binary === undefined) {
    return undefined;
  }
  const work = mkdtempSync(path.join(tmpdir(), 'nitpicker-design-engine-'));
  try {
    const fileList = path.join(work, 'files.txt');
    const target = path.join(work, 'facts.json');
    writeLines(fileList, files, (file) => file);
    const argumentList = [...command, '--out', target, '--project', projectRoot];
    const { status } = run([...argumentList, '--files', fileList], { binary, environment });
    return status === 0 && existsSync(target) ? readJson(target).value : undefined;
  } finally {
    removeQuietly(work);
  }
}
