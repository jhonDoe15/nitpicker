import path from 'node:path';
import type { Finding } from '../../../../../shared/values/findings.mts';
import { withTypedFacts } from '../../../adapters/quality-areas/runners/program/typed-facts.mts';
import { headPolicyEnvironment, withHeadPolicyFile } from '../../head-policy.mts';
import { structureFindings } from '../structure-findings.mts';

type Policy = Readonly<Record<string, unknown>>;

const policyRoot = path.resolve(import.meta.dirname, '../../../../..');

/** What the structure check says about a project in the rules asked for, and why a check could not run. */
export function typedFindings(
  projectRoot: string,
  rules: readonly string[],
  policy: Policy = {},
): Finding[] {
  const whole = { exclude: [], layout: {}, exceptions: [], thresholds: {}, metrics: false };
  return withHeadPolicyFile({ ...whole, ...policy }, (policyFile) => {
    const environment = { ...process.env, ...headPolicyEnvironment(policyFile) };
    return withTypedFacts({ projectRoot, policyRoot, environment }, (typed) =>
      structureFindings({ projectRoot, analyzerName: 'structure', typed }, environment),
    );
  }).filter(({ rule, classification }) => rules.includes(rule) || classification === 'tool-error');
}
