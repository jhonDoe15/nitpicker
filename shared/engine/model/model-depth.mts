import { mkdtempSync, writeFileSync } from 'node:fs';
import path from 'node:path';
import { runTemporaryFolder } from '../../processes/run-folder/run-folder.mts';
import type { EngineHooks } from '../engine-run.mts';
import { fieldOf, listOf } from '../../values/readers.mts';
import { removeQuietly } from '../../values/cleanup/remove-quietly.mts';
import { type EngineFactsRequest, notedFacts } from './engine-facts.mts';

const DEPTH_STEP = {
  step: 'shallow-module',
  tool: 'structure',
  label: 'another check',
  unchecked: 'The shallow-module rule',
};

type ModelPackage = {
  readonly name: string;
  readonly dir: string;
  readonly entries: readonly string[];
  readonly unmapped: boolean;
};

export type ModelDepthRequest = EngineFactsRequest & {
  readonly language: 'java' | 'typescript';
  readonly packages?: readonly ModelPackage[];
};

export function modelDepth(
  { language, packages = [], ...request }: ModelDepthRequest,
  hooks: EngineHooks = {},
): readonly unknown[] {
  if (request.files.length === 0) {
    return [];
  }
  const files = request.files.map((file) => path.posix.normalize(file.replaceAll('\\', '/')));
  const work = mkdtempSync(path.join(runTemporaryFolder(), 'nitpicker-model-packages-'));
  try {
    const command: [string, ...string[]] = ['context', '--language', language];
    if (packages.length > 0) {
      const listed = path.join(work, 'packages.json');
      writeFileSync(listed, JSON.stringify(packages));
      command.push('--packages', listed);
    }
    return listOf(
      fieldOf(notedFacts({ step: DEPTH_STEP, command }, { ...request, files }, hooks), 'depth'),
    );
  } finally {
    removeQuietly(work);
  }
}
