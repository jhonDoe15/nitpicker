import type { Finding } from '../../../adapters/static-checks/shared.mts';
import { headPolicyEnvironment, withHeadPolicyFile } from '../../head-policy.mts';
import { structureFindings } from '../structure-findings.mts';
import type { PolicyInput } from './policy-views.mts';

type CheckedProject = {
  readonly projectRoot: string;
  readonly liveProjectRoot?: string | undefined;
  readonly policy?: PolicyInput;
};

/** What the structure check says about a project in the rules asked for. */
export function findingsOfRules(
  rules: readonly string[],
  { projectRoot, liveProjectRoot, policy = {} }: CheckedProject,
): Finding[] {
  return withHeadPolicyFile({ metrics: false, ...policy }, (policyFile) =>
    structureFindings(
      { projectRoot, liveProjectRoot, analyzerName: 'structure' },
      headPolicyEnvironment(policyFile),
    ).filter(({ rule }) => rules.includes(rule)),
  );
}
