import path from 'node:path';
import { toPosix } from '../../../layout.mts';
import { layoutProductionMatcher } from '../production-config.mts';
import type { ScanAsked } from './scan-types.mts';

export function projectFiles({ layout, projectRoot, walk }: ScanAsked): {
  readonly files: readonly string[];
  readonly productionFiles: readonly string[];
  readonly supportFiles: readonly string[];
} {
  const files = walk([projectRoot], layout, projectRoot).map(toPosix);
  const isProduction = layoutProductionMatcher(layout);
  const production = new Set(
    files.filter((file) => isProduction(path.relative(projectRoot, file))),
  );
  return {
    files,
    productionFiles: [...production],
    supportFiles: files.filter((file) => !production.has(file)),
  };
}
