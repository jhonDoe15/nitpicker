import { conventionStyle } from '../definitions.mts';
import type { StyleParts } from '../typed/convention-types.mts';
import { loadLanguages } from '../../languages/language-table.mts';

await loadLanguages(['typescript']);

export function projectStyle(
  preset: string | undefined,
  { config, projectRoot }: { config: Record<string, unknown>; projectRoot: string },
): StyleParts {
  return conventionStyle(preset, {
    config,
    projectRoot,
    headPolicy: undefined,
    source: { paths: () => [], readMany: () => new Map() },
    configRoot: () => ({ path: projectRoot, snapshot: 'head', dispose: () => {}, notes: [] }),
  });
}
