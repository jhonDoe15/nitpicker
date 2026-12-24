import { findEngine } from '../../engine/engine-binary.mts';
import { engineEnvironment } from '../../engine/engine-environment.config.mts';
import { HYGIENE_RULE_IDS } from '../../project-rules/hygiene-rules.mts';
import { engineHygieneFindings } from './engine-rows.mts';
import type { RepositoryContext } from '../check-types.mts';
import type { Finding } from '../../values/findings.mts';

const FORWARDED = new Set<string>([HYGIENE_RULE_IDS.testMirrorsImplementation]);
const JAVA_TEST = /(?:^|\/)src\/(?:test|integrationTest|testFixtures)\/.*\.java$/u;

export function engineTestFindings(
  tool: string,
  { projectRoot, files }: RepositoryContext,
  binary: string | undefined = findEngine(engineEnvironment()),
): Finding[] {
  if (binary === undefined || !files.some((file) => JAVA_TEST.test(file))) {
    return [];
  }
  return engineHygieneFindings({
    tool,
    binary,
    rules: FORWARDED,
    commandArguments: (list) => [
      'mirrored-expectations',
      '--root',
      projectRoot,
      '--files',
      list('head', files),
    ],
  });
}
