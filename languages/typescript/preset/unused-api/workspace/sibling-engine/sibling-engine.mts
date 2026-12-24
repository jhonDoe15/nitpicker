import { mkdtempSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
import path from 'node:path';
import type TypeScript from 'typescript';
import { runTemporaryFolder } from '../../../../../../shared/processes/run-folder/run-folder.mts';
import { findEngine } from '../../../../../../shared/engine/engine-binary.mts';
import { runEngineSync } from '../../../../../../shared/engine/engine-run.mts';
import { IMPORT_SCANS_VARIABLE } from '../../../../../../shared/engine/import-scans/import-scans-folder.mts';
import type { Environment } from '../../../../../../shared/processes/environment.mts';
import { fieldOf, optionalText, parseJson } from '../../../../../../shared/values/readers.mts';
import { aliasEntries, baseUrlOf } from '../sibling-imports.mts';
import type { PackageEntry } from '../workspace-types.mts';

export type EngineSiblingRequest = {
  readonly projectRoot: string;
  readonly roots: readonly string[];
  readonly packages: readonly PackageEntry[];
  readonly excludedGlobs: readonly string[];
  readonly options: TypeScript.CompilerOptions;
  readonly environment: Environment;
};

const COMMAND = 'typescript-sibling-files';
const SWITCH = 'NITPICKER_STRUCTURE_ENGINE';
const TIME_LIMIT_MS = 10 * 60 * 1000;

function checkNotRequired(environment: Environment, reason: string): void {
  if (environment[SWITCH] === 'required') {
    throw new Error(`${SWITCH}=required, but ${reason}`);
  }
}

function requestText(request: EngineSiblingRequest): string {
  const { projectRoot, roots, packages, excludedGlobs, options, environment } = request;
  const baseUrl = baseUrlOf(options);
  return JSON.stringify({
    projectRoot,
    roots,
    packages: packages.map(({ dir, name }) => ({ dir, name })),
    excludedGlobs,
    aliases: aliasEntries(projectRoot, options),
    baseUrl: baseUrl === undefined ? null : path.resolve(baseUrl),
    scans: environment[IMPORT_SCANS_VARIABLE] ?? null,
  });
}

function filesOf(answer: unknown): string[] | undefined {
  const files = fieldOf(answer, 'files');
  if (!Array.isArray(files)) {
    return undefined;
  }
  const texts = files.map((file) => optionalText(file));
  return texts.every((file) => file !== undefined) ? texts : undefined;
}

function answerIn(
  folder: string,
  binary: string,
  request: EngineSiblingRequest,
): string[] | undefined {
  const requestFile = path.join(folder, 'request.json');
  const out = path.join(folder, 'out.json');
  writeFileSync(requestFile, requestText(request));
  const { status, stderr } = runEngineSync([COMMAND, '--request', requestFile, '--out', out], {
    binary,
    timeoutMs: TIME_LIMIT_MS,
  });
  if (status !== 0) {
    checkNotRequired(
      request.environment,
      `${COMMAND} ended with status ${String(status)}: ${stderr.trim()}`,
    );
    return undefined;
  }
  return readAnswer(out, request.environment);
}

function readAnswer(out: string, environment: Environment): string[] | undefined {
  try {
    return filesOf(parseJson(readFileSync(out, 'utf8')));
  } catch (error) {
    checkNotRequired(environment, `its output could not be read: ${String(error)}`);
    return undefined;
  }
}

/**
 * The sibling files the package's program takes in, picked by the engine, or undefined when Node has to pick them:
 * the engine is off or missing, or it handed the request back.
 */
export function engineSiblingFiles(request: EngineSiblingRequest): string[] | undefined {
  const { environment } = request;
  if (environment[SWITCH] === 'off') {
    return undefined;
  }
  if (request.roots.length === 0) {
    return [];
  }
  const binary = findEngine(environment);
  if (binary === undefined) {
    checkNotRequired(environment, 'there is no engine binary');
    return undefined;
  }
  const folder = mkdtempSync(path.join(runTemporaryFolder(), 'nitpicker-siblings-'));
  try {
    return answerIn(folder, binary, request);
  } finally {
    rmSync(folder, { recursive: true, force: true });
  }
}
