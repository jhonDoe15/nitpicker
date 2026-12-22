import path from 'node:path';
import type { EngineHooks } from '../../../../../shared/engine/engine-run.mts';
import { fieldOf, listOf } from '../../../../../shared/values/readers.mts';
import { type EngineFactsRequest, engineFacts } from './engine-facts.mts';

export function modelDepth(
  request: EngineFactsRequest,
  hooks: EngineHooks = {},
): readonly unknown[] {
  if (request.files.length === 0) {
    return [];
  }
  const files = request.files.map((file) => path.posix.normalize(file.replaceAll('\\', '/')));
  const model = engineFacts(['context', '--language', 'java'], { ...request, files }, hooks);
  return listOf(fieldOf(model, 'depth'));
}
