import {
  frameworkConventions,
  hasScopePackage,
  reactMajorOf,
  scopePackage,
} from '../eslint-config/scope-support.mts';
import { stylingApproachFor } from '../eslint-config/react/react-styling.mts';
import { resolveLayoutFor } from '../layout.mts';
import { markedGeneratedFiles } from '../layout/generated-files.mts';
import { playwrightFiles } from '../layout/end-to-end-policy/playwright-files.mts';
import type { HeadPolicyFile, ScopeSettings } from './head-policy-types.mts';
import type { MayHold } from '../../../../shared/engine/words/files-with-words.mts';
import { sourceWords } from './source-words.mts';
import { customRulesFact } from '../../../../shared/custom-rules/rule-files.mts';

type Fields = Readonly<Record<string, unknown>>;

export function withDetectedScopes(
  policy: HeadPolicyFile,
  projectRoot: string,
  {
    customRules,
    preset,
  }: {
    readonly customRules?: readonly string[] | undefined;
    readonly preset?: string | undefined;
  },
): Fields {
  const mayHold = sourceWords(projectRoot);
  const generatedFiles = markedGeneratedFiles(projectRoot, mayHold.generated);
  return {
    generatedFiles,
    playwrightFiles: playwrightFiles(projectRoot, mayHold.playwright),
    ...detectedScopes({ ...policy, generatedFiles }, projectRoot, mayHold.starts),
    ...customRulesFact(projectRoot, customRules, { preset }),
  };
}

function detectedScope(
  policy: HeadPolicyFile,
  projectRoot: string,
  scope: 'react' | 'i18n',
): ScopeSettings & { enabled: unknown } {
  return {
    ...policy[scope],
    enabled: policy[scope]?.enabled ?? hasScopePackage(projectRoot, scope),
  };
}

function detectedScopes(
  policy: HeadPolicyFile,
  projectRoot: string,
  mayStart: MayHold | undefined,
): Fields {
  const scopes = {
    react: detectedScope(policy, projectRoot, 'react'),
    i18n: detectedScope(policy, projectRoot, 'i18n'),
  };
  const iconPackage = scopePackage(projectRoot, 'icons');
  const major = scopes.react.enabled ? reactMajorOf(projectRoot) : undefined;
  const styling = scopes.react.enabled
    ? stylingApproachFor({ projectRoot, react: scopes.react, layout: resolveLayoutFor(policy) })
    : undefined;
  const frameworks = frameworkConventions(projectRoot, mayStart);
  const detected = frameworks.defaultExports.length + frameworks.entryPoints.length > 0;
  return {
    ...scopes,
    ...(detected ? { frameworks } : {}),
    react: {
      ...scopes.react,
      ...(iconPackage === undefined ? {} : { iconPackage }),
      ...(major === undefined ? {} : { major }),
      ...(styling === undefined ? {} : { styling }),
    },
  };
}
