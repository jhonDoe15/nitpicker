import { existsSync, mkdtempSync } from 'node:fs';
import path from 'node:path';
import { runTemporaryFolder } from '../../processes/run-folder/run-folder.mts';
import { findEngine } from '../engine-binary.mts';
import {
  type EngineEnvironment,
  type EngineHooks,
  type EngineRun,
  NOT_FOUND,
  runEngineSync,
} from '../engine-run.mts';
import { readJson } from '../../values/json/json-read.mts';
import { writeLines } from '../../filesystem.mts';
import { noteFailedEngine, noteMissingEngine } from '../notices/notice-scope.mts';
import type { NoticeStep } from '../notices/engine-notices.mts';
import { removeQuietly } from '../../values/cleanup/remove-quietly.mts';

export type EngineFactsRequest = {
  readonly projectRoot: string;
  readonly files: readonly string[];
  readonly environment: EngineEnvironment;
};

export type EngineAnswer = { readonly value?: unknown; readonly ended: EngineRun };

export function engineAnswer(
  command: readonly string[],
  { projectRoot, files, environment }: EngineFactsRequest,
  { run = (argumentList, options) => runEngineSync(argumentList, options) }: EngineHooks = {},
): EngineAnswer {
  const binary = findEngine(environment);
  if (binary === undefined) {
    return { ended: NOT_FOUND };
  }
  const work = mkdtempSync(path.join(runTemporaryFolder(), 'nitpicker-design-engine-'));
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

export function notedFacts(
  {
    step,
    command,
  }: { readonly step: NoticeStep; readonly command: readonly [string, ...string[]] },
  request: EngineFactsRequest,
  hooks: EngineHooks = {},
): unknown {
  const { value, ended } = engineAnswer(command, request, hooks);
  if (ended === NOT_FOUND) {
    noteMissingEngine(step);
  } else if (value === undefined) {
    noteFailedEngine(step, command[0], ended);
  }
  return value;
}
