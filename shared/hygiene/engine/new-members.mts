import { findEngine } from '../../engine/engine-binary.mts';
import { engineEnvironment } from '../../engine/engine-environment.config.mts';
import { HYGIENE_RULE_IDS } from '../../project-rules/hygiene-rules.mts';
import { engineHygieneFindings } from './engine-rows.mts';
import type { RepositoryContext } from '../check-types.mts';
import type { Finding } from '../../values/findings.mts';

const FORWARDED = new Set<string>([HYGIENE_RULE_IDS.newMemberHitsDefault]);
const SOURCE = /\.(?:java|[cm]?ts|tsx)$/u;

export function newMemberFindings(
  tool: string,
  { projectRoot, files, baselineRoot, baseFiles }: RepositoryContext,
  binary: string | undefined = findEngine(engineEnvironment()),
): Finding[] {
  if (baselineRoot === undefined || baseFiles === undefined) {
    return [];
  }
  const [head, base] = [files, baseFiles].map((each) => each.filter((file) => SOURCE.test(file)));
  if (head?.length === 0 || base?.length === 0) {
    return [];
  }
  return engineHygieneFindings({
    tool,
    binary,
    rules: FORWARDED,
    unchecked: 'The search for new members that fall into a silent default',
    classification: 'descriptive',
    commandArguments: (list) => [
      'new-members',
      '--root',
      projectRoot,
      '--files',
      list('head', head),
      '--base',
      baselineRoot,
      '--base-files',
      list('base', base),
    ],
  });
}
