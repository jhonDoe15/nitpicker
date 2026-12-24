import { findEngine } from '../../../engine/engine-binary.mts';
import { engineEnvironment } from '../../../engine/engine-environment.config.mts';
import { HYGIENE_RULE_IDS } from '../../../project-rules/hygiene-rules.mts';
import { engineHygieneFindings } from '../../engine/engine-rows.mts';
import { isMigrationFile } from '../migration-files.mts';
import type { RepositoryContext } from '../../check-types.mts';
import type { Finding } from '../../../values/findings.mts';

const FORWARDED = new Set<string>([
  HYGIENE_RULE_IDS.migrationChanged,
  HYGIENE_RULE_IDS.migrationNotNull,
  HYGIENE_RULE_IDS.persistedEnumChanged,
]);

export function engineMigrationFindings(
  tool: string,
  { projectRoot, files, baselineRoot, baseFiles }: RepositoryContext,
  binary: string | undefined = findEngine(engineEnvironment()),
): Finding[] {
  if (
    binary === undefined ||
    baselineRoot === undefined ||
    baseFiles === undefined ||
    !baseFiles.some((file) => isMigrationFile(file) || file.endsWith('.java'))
  ) {
    return [];
  }
  return engineHygieneFindings({
    tool,
    binary,
    rules: FORWARDED,
    commandArguments: (list) => [
      'migrations',
      '--root',
      projectRoot,
      '--files',
      list('head', files),
      '--base',
      baselineRoot,
      '--base-files',
      list('base', baseFiles),
    ],
  });
}
