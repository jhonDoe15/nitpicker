import path from 'node:path';
import { insertBeforeRoute } from '../../../../../../shared/messages/exception-sentence.mts';
import { RULE_IDS } from '../../../../../../shared/policy.mts';
import type { Finding } from '../../../static-checks/shared.mts';

const SPLIT_RULES: ReadonlySet<string> = new Set([
  RULE_IDS.functionLines,
  RULE_IDS.functionStatements,
]);
const DOMAIN_HINT =
  'Code you move to domain/ must be pure: readonly parameters, properties and return types, no let, no loops, and no push, Map.set or other mutation.';

function canMoveToDomain(file: string, sourceRoots: readonly string[]): boolean {
  return sourceRoots.some((root) => {
    const features = path.posix.join(root, 'main/features/');
    const [, folder = ''] = file.startsWith(features) ? file.slice(features.length).split('/') : [];
    return folder !== '' && folder !== 'domain';
  });
}

export function withDomainHint(sourceRoots: readonly string[]): (finding: Finding) => Finding {
  return (finding) =>
    SPLIT_RULES.has(finding.rule) && canMoveToDomain(finding.path, sourceRoots)
      ? { ...finding, message: insertBeforeRoute(finding.message, DOMAIN_HINT) }
      : finding;
}
