import { existsSync, mkdtempSync } from 'node:fs';
import { tmpdir } from 'node:os';
import path from 'node:path';
import { findEngine } from '../engine-binary.mts';
import {
  type EngineEnvironment,
  type EngineHooks,
  type EngineRun,
  runEngineSync,
} from '../engine-run.mts';
import { readJson } from '../../hygiene/files/known-files.mts';
import { writeLines } from '../../filesystem.mts';
import { removeQuietly } from '../../values/cleanup/remove-quietly.mts';

export type EngineFactsRequest = {
  readonly projectRoot: string;
  readonly files: readonly string[];
  readonly environment: EngineEnvironment;
};

export type EngineAnswer = { readonly value?: unknown; readonly ended: EngineRun };

const NO_BINARY: EngineRun = {
  status: undefined,
  stdout: '',
  stderr: 'nitpicker-engine is not available for this platform',
};

export function engineAnswer(
  command: readonly string[],
  { projectRoot, files, environment }: EngineFactsRequest,
  { run = (argumentList, options) => runEngineSync(argumentList, options) }: EngineHooks = {},
): EngineAnswer {
  const binary = findEngine(environment);
  if (binary === undefined) {
    return { ended: NO_BINARY };
  }
  const work = mkdtempSync(path.join(tmpdir(), 'nitpicker-design-engine-'));
  try {
    const fileList = path.join(work, 'files.txt');
    const target = path.join(work, 'facts.json');
    writeLines(fileList, files, (file) => file);
    const argumentList = [...command, '--out', target, '--project', projectRoot];
    const ended = run([...argumentList, '--files', fileList], { binary, environment });
    return ended.status === 0 && existsSync(target)
      ? { value: readJson(target).value, ended }
      : { ended };
  } finally {
    removeQuietly(work);
  }
}

export function engineFacts(
  command: readonly string[],
  request: EngineFactsRequest,
  hooks: EngineHooks = {},
): unknown {
  return engineAnswer(command, request, hooks).value;
}
