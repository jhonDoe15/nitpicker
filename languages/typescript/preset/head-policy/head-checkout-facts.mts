import { projectConfigTools } from '../project-tools/project-config-files.mts';
import { headCapturedFacts } from '../project-tools/project-tool-policy.mts';
import { picked } from '../typed/head-policy-views.mts';
import { omitted } from '../../../../shared/config.mts';
import { hasField } from '../../../../shared/values/readers.mts';
import type { HeadPolicyFile, ToolSettings } from '../typed/head-policy-types.mts';

type ToolRecord = Record<string, ToolSettings | undefined>;

export function usesProjectConfig(precedence: readonly string[] | undefined): boolean {
  return precedence?.includes('project') === true;
}

const HEAD_CHECKOUT_FACTS = [
  'conventions',
  'conventionPins',
  'votedConventions',
  'generatedFiles',
  'playwrightFiles',
  'frameworks',
  'libraries',
  'spring',
  'featureFolders',
  'kotlin',
  'customRules',
];
const SCOPE_FACTS = [
  ['react', ['enabled', 'iconPackage', 'major', 'styling', 'autoCleanup']],
  ['i18n', ['enabled']],
] as const;

const HEAD_TOOL_FACTS = [
  ['prettier', ['projectConfigDigest']],
  ['eslint', ['projectConfigFile', 'projectConfigDigest', 'projectConfigMissing']],
] as const;

function layeredToolFacts(tools: ToolRecord, headPolicy: HeadPolicyFile): ToolRecord {
  const layered: ToolRecord = { ...tools };
  for (const [tool, keys] of HEAD_TOOL_FACTS) {
    const current = layered[tool];
    if (current !== undefined && usesProjectConfig(current.precedence)) {
      layered[tool] = {
        ...omitted(current, keys),
        ...picked({ ...headPolicy.tools?.[tool] }, keys),
      };
    }
  }
  return layered;
}

function headToolFacts(policy: HeadPolicyFile, headPolicy: HeadPolicyFile): HeadPolicyFile {
  if (policy.tools === undefined) {
    return {};
  }
  const tools = layeredToolFacts(policy.tools, headPolicy);
  for (const tool of ['jscpd', 'stryker', 'typescript', 'tests', ...projectConfigTools()]) {
    if (usesProjectConfig(tools[tool]?.precedence)) {
      tools[tool] = headCapturedFacts(tools[tool], headPolicy.tools?.[tool]);
    }
  }
  return { tools };
}

function headTestPlacement(policy: HeadPolicyFile, headPolicy: HeadPolicyFile): HeadPolicyFile {
  return headPolicy.layout?.colocatedTests === true
    ? { layout: { ...policy.layout, colocatedTests: true } }
    : {};
}

export function withHeadCheckoutFacts(
  policy: HeadPolicyFile,
  headPolicy: HeadPolicyFile = {},
): HeadPolicyFile {
  return {
    ...policy,
    ...headTestPlacement(policy, headPolicy),
    ...picked(headPolicy, HEAD_CHECKOUT_FACTS),
    ...Object.fromEntries(
      SCOPE_FACTS.filter(([scope]) => hasField(headPolicy, scope)).map(([scope, keys]) => [
        scope,
        { ...policy[scope], ...picked({ ...headPolicy[scope] }, keys) },
      ]),
    ),
    ...headToolFacts(policy, headPolicy),
  };
}
