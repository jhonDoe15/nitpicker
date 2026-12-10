import { createHash } from 'node:crypto';
import { existsSync, readFileSync } from 'node:fs';
import path from 'node:path';
import {
  builtInExcludedGlobs,
  existingRoots,
  resolveLayout,
  resolveLayoutFor,
  sourceRoots,
  testRoots,
} from './layout.mts';
import { detectLibraries } from './libraries/project-libraries.mts';
import { hasPrettierConventions } from '../conventions/prettier-conventions.mts';
import { withDetectedScopes } from './typed/detected-scopes.mts';
import { customRulesFact } from '../../../shared/custom-rules/rule-files.mts';
import { withTestRunnerFacts } from './test-runner/detect-runner.mts';
import {
  headToolConfigs,
  jscpdPolicy,
  matcherOf,
  readPolicyFile,
  readPolicySource,
} from './typed/head-policy-views.mts';
import { resolveHeadPolicy as resolveSharedPolicy } from '../../../shared/head-policy.mts';
import { isPlainObject, optionalText, textsOf } from '../../../shared/values/readers.mts';
import type { Environment } from '../../../shared/processes/environment.mts';
import { withProjectToolConfigs } from './project-tools/project-tool-policy.mts';
import { usesProjectConfig } from './head-policy/head-checkout-facts.mts';
import { eslintProjectFacts } from './eslint-project/project-config.mts';
import type {
  HeadConfig,
  HeadLayout,
  HeadPolicy,
  HeadPolicyFile,
  ToolSettingsMap,
} from './typed/head-policy-types.mts';

type FileMatcher = (file: string) => boolean;

export { withHeadCheckoutFacts } from './head-policy/head-checkout-facts.mts';
export { headPolicyEnvironment, withHeadPolicyFile } from '../../../shared/head-policy.mts';

export const defaultLayout = { sourceRoots, testRoots, excludedGlobs: builtInExcludedGlobs };

const PRETTIER_PROJECT_FILES = [
  '.prettierrc',
  '.prettierrc.json',
  '.prettierrc.json5',
  '.prettierrc.yaml',
  '.prettierrc.yml',
  '.prettierrc.toml',
  '.prettierrc.js',
  '.prettierrc.cjs',
  '.prettierrc.mjs',
  '.prettierrc.ts',
  '.prettierrc.cts',
  '.prettierrc.mts',
  'prettier.config.js',
  'prettier.config.cjs',
  'prettier.config.mjs',
  'prettier.config.ts',
  'prettier.config.cts',
  'prettier.config.mts',
  '.prettierignore',
  '.editorconfig',
  'package.json',
];

function withTestPlacement(
  policy: HeadPolicyFile,
  projectRoot: string | undefined,
): HeadPolicyFile {
  if (
    projectRoot === undefined ||
    existingRoots(projectRoot, resolveLayout(policy.layout).testRoots).length > 0
  ) {
    return policy;
  }
  return { ...policy, layout: { ...policy.layout, colocatedTests: true } };
}

const SCOPED_PRESETS = [undefined, 'typescript', 'javascript'];

export function resolveHeadPolicy(config: HeadConfig = {}, projectRoot?: string): HeadPolicyFile {
  const { react, i18n, ...shared } = resolveSharedPolicy(config);
  const policy = withTestPlacement(
    {
      ...shared,
      ...(isPlainObject(react) ? { react } : {}),
      ...(isPlainObject(i18n) ? { i18n } : {}),
    },
    projectRoot,
  );
  return projectRoot === undefined ? policy : withProjectFacts(policy, config, projectRoot);
}

function withJscpdPolicy(
  tools: HeadPolicyFile['tools'],
  projectRoot: string,
): HeadPolicyFile['tools'] {
  const jscpd = jscpdPolicy(tools?.jscpd, projectRoot);
  return jscpd === undefined ? tools : { ...tools, jscpd };
}

function withProjectFacts(
  policy: HeadPolicyFile,
  config: HeadConfig,
  projectRoot: string,
): HeadPolicyFile {
  const preset = optionalText(config['preset']);
  const scoped = SCOPED_PRESETS.includes(preset);
  const disabled = config['disable'];
  const tools = withProjectToolConfigs(
    headToolConfigs(withJscpdPolicy(policy.tools, projectRoot), { policy, config }, projectRoot),
    projectRoot,
    Array.isArray(disabled) ? { disabled: textsOf(disabled) } : {},
  );
  const withScopes = {
    ...policy,
    ...(scoped
      ? {
          ...withDetectedScopes(policy, projectRoot, { customRules: config.customRules, preset }),
          libraries: detectLibraries(projectRoot, excludedPathMatcher(policy)),
        }
      : {}),
    ...(preset === 'java'
      ? customRulesFact(projectRoot, config.customRules, {
          preset,
          disabled: Array.isArray(disabled) ? textsOf(disabled) : [],
        })
      : {}),
    ...(tools === undefined ? {} : { tools: withToolFacts(tools, projectRoot) }),
  };
  return scoped
    ? withTestRunnerFacts(withScopes, projectRoot, resolveLayoutFor(withScopes))
    : withScopes;
}

function withToolFacts(tools: ToolSettingsMap, projectRoot: string): ToolSettingsMap {
  const { prettier, eslint } = tools;
  return {
    ...tools,
    ...(usesProjectConfig(prettier?.precedence)
      ? { prettier: { ...prettier, projectConfigDigest: projectFilesDigest(projectRoot) } }
      : {}),
    ...(usesProjectConfig(eslint?.precedence)
      ? { eslint: { ...eslint, ...eslintProjectFacts(projectRoot) } }
      : {}),
  };
}

function excludedPathMatcher(policy: HeadPolicyFile): FileMatcher {
  const matchers = resolveLayoutFor(policy).excludedGlobs.map(matcherOf);
  return (file) => matchers.some((matcher) => matcher.test(file));
}

function projectFilesDigest(projectRoot: string): string {
  const hash = createHash('sha256');
  for (const name of PRETTIER_PROJECT_FILES) {
    const filePath = path.join(projectRoot, name);
    hash.update(`${name}\0${existsSync(filePath) ? readFileSync(filePath, 'utf8') : ''}\0`);
  }
  return hash.digest('hex');
}

export function typecheckEngine(environment: Environment = process.env): string {
  return readHeadPolicy(environment).tools.typescript?.engine ?? 'native';
}

export function prettierPrecedence(environment: Environment = process.env): readonly string[] {
  return readHeadPolicy(environment).tools.prettier?.precedence ?? ['nitpicker'];
}

export function usesLayeredPrettier(environment: Environment = process.env): boolean {
  const policy = readHeadPolicy(environment);
  return (
    usesProjectConfig(policy.tools.prettier?.precedence) ||
    hasPrettierConventions(policy.conventions)
  );
}

function listDefaults(policy: HeadPolicyFile) {
  return {
    exclude: policy.exclude ?? [],
    exceptions: policy.exceptions ?? [],
    generatedFiles: policy.generatedFiles ?? [],
  };
}

function sectionDefaults(policy: HeadPolicyFile) {
  return {
    thresholds: policy.thresholds ?? {},
    react: policy.react ?? {},
    i18n: policy.i18n ?? {},
    duplicates: policy.duplicates ?? {},
    testConsole: policy.testConsole ?? {},
    history: policy.history ?? {},
  };
}

export function readHeadPolicy(environment: Environment = process.env): HeadPolicy {
  const policy = readPolicyFile(environment);
  return {
    ...listDefaults(policy),
    ...sectionDefaults(policy),
    layout: { ...defaultLayout, ...policy.layout },
    preset: policy.preset,
    tools: policy.tools ?? {},
    conventions: policy.conventions,
    conventionPins: policy.conventionPins,
    libraries: policy.libraries,
    frameworks: { defaultExports: [], entryPoints: [], ...policy.frameworks },
    ...(policy.protocols === undefined ? {} : { protocols: policy.protocols }),
  };
}

function lastResolved(): (key: string, resolve: () => HeadLayout) => HeadLayout {
  const resolved = new Map<string, HeadLayout>();
  return (key, resolve) => {
    const known = resolved.get(key);
    if (known !== undefined) {
      return known;
    }
    resolved.clear();
    const created = resolve();
    resolved.set(key, created);
    return created;
  };
}

const layoutForPolicy = lastResolved();

export function readLayout(environment: Environment = process.env): HeadLayout {
  const { policyFile, text } = readPolicySource(environment);
  return layoutForPolicy(JSON.stringify([policyFile, text]), () => resolvedLayout(environment));
}

function resolvedLayout(environment: Environment): HeadLayout {
  const policy = readHeadPolicy(environment);
  return {
    ...resolveLayoutFor({ ...policy, layout: readPolicyFile(environment).layout }),
    entryPoints: [...(policy.layout.entryPoints ?? []), ...policy.frameworks.entryPoints],
  };
}
