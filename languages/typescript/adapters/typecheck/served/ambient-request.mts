import { randomUUID } from 'node:crypto';
import { readFileSync } from 'node:fs';
import { rm } from 'node:fs/promises';
import path from 'node:path';
import type { Environment } from '../../../../../shared/processes/environment.mts';
import { RUN_FILE_PREFIX } from '../../../../../shared/project-files/folders/entry-digests.mts';
import { valueOr } from '../../../../../shared/values/attempt/attempt.mts';
import { fieldOf, parseJson, textsOf } from '../../../../../shared/values/readers.mts';
import { ambientFilesOf } from '../../../preset/project-configs/typescript/ambient/ambient-files.mts';
import { ambientAncestor } from '../../../preset/project-configs/typescript/ancestor-options.mts';
import {
  trackTemporaryPath,
  untrackTemporaryPath,
} from '../../../../../core/tooling/temporary-files.mts';

/** What the engine needs to leave out the ambient files that change nothing in a package. */
export type AmbientRequest = {
  readonly files: readonly string[];
  readonly folder: string;
  readonly graph: string;
  readonly narrowed: string;
};

type AmbientSource = {
  readonly configPath: string;
  readonly reportedRoot?: string | undefined;
  readonly environment: Environment;
};

function outsideFiles(configPath: string): readonly string[] {
  const config = valueOr((): unknown => parseJson(readFileSync(configPath, 'utf8')), undefined);
  const files = fieldOf(config, 'files');
  return Array.isArray(files) ? textsOf(files).filter((file) => file.startsWith('../')) : [];
}

export function ambientRequest(source: AmbientSource): AmbientRequest | undefined {
  const { configPath, reportedRoot, environment } = source;
  if (reportedRoot === undefined || outsideFiles(configPath).length === 0) {
    return undefined;
  }
  const ancestor = ambientAncestor(reportedRoot);
  if (ancestor === undefined) {
    return undefined;
  }
  const folder = path.dirname(ancestor);
  const name = `${RUN_FILE_PREFIX}ambient-${randomUUID()}.json`;
  return {
    files: ambientFilesOf(ancestor, environment),
    folder,
    graph: path.join(folder, name),
    narrowed: path.join(path.dirname(path.resolve(configPath)), name),
  };
}

/** Runs the call with the configs it may write tracked, and removes them afterwards. */
export async function withAmbientRequest<T>(
  source: AmbientSource,
  run: (request: AmbientRequest | undefined) => Promise<T>,
): Promise<T> {
  const request = ambientRequest(source);
  const written = request === undefined ? [] : [request.graph, request.narrowed];
  for (const file of written) {
    trackTemporaryPath(file);
  }
  try {
    return await run(request);
  } finally {
    for (const file of written) {
      await rm(file, { force: true });
      untrackTemporaryPath(file);
    }
  }
}
