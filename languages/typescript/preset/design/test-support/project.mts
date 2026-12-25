import { cpSync, mkdirSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import path from 'node:path';
import { withJavascriptOracle } from '../../../../../shared/engine/notices/javascript-oracle.mts';
import { withoutPlace } from '../../../../../shared/rules/design/test-support/places.mts';
import type { Finding } from '../../../../../shared/values/findings.mts';
import { fieldOf, fieldsOf } from '../../../../../shared/values/readers.mts';
import {
  headPolicyEnvironment as untypedHeadPolicyEnvironment,
  withHeadPolicyFile as untypedWithHeadPolicyFile,
} from '../../head-policy.mts';
import { resolveLayoutFor } from '../../layout.mts';
import { layoutTransformFor } from '../../tool-configs.mts';
import { runTypedCheckParts } from '../../../adapters/typed-engine/typed-checks.mts';
import { designFactsPlan, designPlan, modelInputs } from '../analyze.mts';
import { runTypedPlan } from '../../unused-api/engine/typed-plans.mts';
import type { DesignFacts } from '../design-types.mts';
import { analyzeTypedStructure } from '../typed-structure.mts';

type Files = Readonly<Record<string, unknown>>;
type Policy = Readonly<Record<string, unknown>>;
type ProjectOptions = {
  projectRoot: string;
  configPath: string;
  environment: NodeJS.ProcessEnv;
};

const withHeadPolicyFile: <T>(policy: Policy, operation: (policyFile: string) => T) => T =
  untypedWithHeadPolicyFile;
const headPolicyEnvironment: (policyFile: string) => NodeJS.ProcessEnv =
  untypedHeadPolicyEnvironment;

const packageRoot = path.resolve(import.meta.dirname, '../../../../..');
const fixtureRoot = path.resolve(import.meta.dirname, '../../fixtures');
const TYPESCRIPT_CONFIG = 'languages/typescript/preset/defaults/tsconfig.quality.json';
const PRIVATE_PACKAGE = { name: 'fixture', private: true };

function insideRoot(root: string, name: string): string {
  const full = path.resolve(root, name);
  if (!full.startsWith(`${root}${path.sep}`)) {
    throw new Error(`${name} leaves the project`);
  }
  return full;
}

function writeFiles(root: string, files: Files): void {
  for (const [name, text] of Object.entries(files)) {
    const full = insideRoot(root, name);
    mkdirSync(path.dirname(full), { recursive: true });
    writeFileSync(full, typeof text === 'string' ? text : JSON.stringify(text));
  }
}

export function createProject({
  fixture,
  files = {},
  manifest = PRIVATE_PACKAGE,
}: {
  fixture?: string;
  files?: Files;
  manifest?: unknown;
}): string {
  const root = mkdtempSync(path.join(tmpdir(), 'nitpicker-design-'));
  if (fixture !== undefined) {
    cpSync(insideRoot(fixtureRoot, `design-${fixture}`), root, { recursive: true });
  }
  writeFiles(root, { 'package.json': manifest, ...files });
  return root;
}

export type ProjectFacts = DesignFacts;

export function removeProject(root: string): void {
  rmSync(root, { recursive: true, force: true });
}

function withProject<T>(root: string, policy: Policy, run: (options: ProjectOptions) => T): T {
  const fullPolicy = { exclude: [], layout: {}, exceptions: [], thresholds: {}, ...policy };
  return withHeadPolicyFile(fullPolicy, (policyFile) => {
    const configPath = path.join(root, '.nitpicker-test-tsconfig.json');
    const transform = layoutTransformFor(TYPESCRIPT_CONFIG, resolveLayoutFor(fullPolicy));
    const source = readFileSync(path.join(packageRoot, TYPESCRIPT_CONFIG), 'utf8');
    writeFileSync(configPath, transform?.(source, configPath) ?? source);
    const environment = { ...process.env, ...headPolicyEnvironment(policyFile) };
    return run({ projectRoot: root, configPath, environment });
  });
}

export function factsViaEngine(root: string, policy: Policy = {}): ProjectFacts {
  return withProject(root, policy, (options) =>
    runTypedPlan(designFactsPlan(modelInputs(options)), options.environment),
  );
}

export function factsOf(root: string, policy: Policy = {}): ProjectFacts {
  return withJavascriptOracle(() => factsViaEngine(root, policy));
}

const STRUCTURE = 'structure';

function addCompilerOptions(configPath: string, compilerOptions: object): void {
  const config: unknown = JSON.parse(readFileSync(configPath, 'utf8'));
  const merged = { ...fieldsOf(fieldOf(config, 'compilerOptions')), ...compilerOptions };
  writeFileSync(configPath, JSON.stringify({ ...fieldsOf(config), compilerOptions: merged }));
}

export function engineDesignAnswerOf(root: string, compilerOptions: object = {}): unknown {
  return withProject(root, {}, (options) => {
    addCompilerOptions(options.configPath, compilerOptions);
    const { part } = designPlan({ ...options, analyzerName: STRUCTURE });
    return part === undefined ? undefined : runTypedCheckParts([part], options.environment)[0];
  });
}

export function findingsOf(root: string, policy: Policy = {}): Finding[] {
  return withJavascriptOracle(() =>
    withProject(root, policy, (options) =>
      runTypedPlan(designPlan({ ...options, analyzerName: STRUCTURE }), options.environment),
    ),
  );
}

export function typedStructureOf(
  root: string,
  environment: NodeJS.ProcessEnv,
  policy: Policy = {},
): ReturnType<typeof analyzeTypedStructure> {
  return withProject(root, policy, (options) =>
    analyzeTypedStructure({
      ...options,
      environment: { ...options.environment, ...environment },
      analyzerName: STRUCTURE,
    }),
  );
}

export function factsOfFixture(
  fixture: string,
  options: { files?: Files; manifest?: unknown; policy?: Policy } = {},
): ProjectFacts {
  const root = createProject({ fixture, ...options });
  try {
    return factsOf(root, options.policy);
  } finally {
    removeProject(root);
  }
}

export function factsOfFiles(
  files: Files,
  options: { manifest?: unknown; policy?: Policy } = {},
): ProjectFacts {
  const root = createProject({ files, manifest: options.manifest });
  try {
    return factsOf(root, options.policy);
  } finally {
    removeProject(root);
  }
}

export function findingsOfFiles(files: Files, policy: Policy = {}): Finding[] {
  const root = createProject({ files });
  try {
    return findingsOf(root, policy);
  } finally {
    removeProject(root);
  }
}

export function byId<T extends { readonly id: string }>(items: readonly T[], id: string): T {
  const found = items.find((item) => item.id === id);
  if (found === undefined) {
    throw new Error(`no fact with id ${id}`);
  }
  return found;
}

export function callsOf(
  facts: ProjectFacts,
  id: string,
): { target: string; cleanup?: true }[] | undefined {
  return byId(facts.callables, id).calls?.map((call) => withoutPlace(call));
}

export function idsOf(
  files: Record<string, string>,
  policy?: Parameters<typeof factsOfFiles>[1],
): string[] {
  return factsOfFiles(files, policy).callables.map(({ id }) => id);
}
