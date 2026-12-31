import { cpSync, mkdirSync, mkdtempSync, readdirSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import path from 'node:path';
import { MODELLED_DESIGN_RULES } from '../../../../../shared/project-rules/design/design-rules.mts';
import { withoutPlace } from '../../../../../shared/rules/design/test-support/places.mts';
import type { Finding } from '../../../../../shared/values/findings.mts';
import { fieldOf } from '../../../../../shared/values/readers.mts';
import { withTypedFacts } from '../../../adapters/quality-areas/runners/program/typed-facts.mts';
import { runTypedChecks } from '../../../adapters/typed-engine/typed-checks.mts';
import { typedFindings } from '../../structure/test-support/typed-findings.mts';

type Files = Readonly<Record<string, unknown>>;
type Policy = Readonly<Record<string, unknown>>;

type Fact = {
  readonly id: string;
  readonly file: string;
  readonly name: string;
  readonly line: number;
  readonly kind: string;
  readonly exported: boolean;
};

type TypeFact = Fact & {
  readonly fields?: readonly { readonly name: string }[];
  readonly cases?: readonly string[];
  readonly adorned?: true;
  readonly references?: readonly string[];
};

type CallableFact = Fact & {
  readonly owner?: string;
  readonly entry?: true;
  readonly refuses?: true;
  readonly params?: readonly unknown[];
  readonly returns?: string;
  readonly forward?: unknown;
  readonly calls?: readonly { target: string; cleanup?: true; statement?: string }[];
  readonly references?: unknown;
  readonly paramUses?: unknown;
  readonly ownFields?: unknown;
  readonly returnsField?: unknown;
  readonly decisions?: unknown;
  readonly reads?: unknown;
};

/** What the engine's design check says about the source files of a project. */
export type ProjectFacts = {
  readonly modules: readonly { readonly file: string; readonly role: string }[];
  readonly types: readonly TypeFact[];
  readonly callables: readonly CallableFact[];
};

const policyRoot = path.resolve(import.meta.dirname, '../../../../..');
const fixtureRoot = path.resolve(import.meta.dirname, '../../fixtures');
const PRIVATE_PACKAGE = { name: 'fixture', private: true };
const SOURCE = /(?<!\.d)\.[cm]?[jt]sx?$/u;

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

export function removeProject(root: string): void {
  rmSync(root, { recursive: true, force: true });
}

function sourceFiles(root: string): string[] {
  return readdirSync(root, { recursive: true, encoding: 'utf8' })
    .map((file) => file.replaceAll(path.sep, '/'))
    .filter((file) => SOURCE.test(file) && !file.startsWith('node_modules/'))
    .toSorted((left, right) => left.localeCompare(right));
}

function isProjectFacts(value: unknown): value is Pick<ProjectFacts, 'types' | 'callables'> {
  return Array.isArray(fieldOf(value, 'types')) && Array.isArray(fieldOf(value, 'callables'));
}

export function factsOf(root: string): ProjectFacts {
  const files = sourceFiles(root);
  const input = {
    files: files.map((file) => [path.join(root, file), { path: file, frameworkDefault: false }]),
    anySpecifier: false,
    pathPrefixes: [],
    published: false,
  };
  const { env: environment } = process;
  const outcome = withTypedFacts({ projectRoot: root, policyRoot, environment }, (typed) =>
    runTypedChecks({
      project: String(typed?.['config']),
      checks: ['design'],
      inputs: { design: input },
      environment,
    }),
  );
  const facts = outcome.checks?.['design'];
  if (!isProjectFacts(facts)) {
    throw new Error(`The engine gave no design facts: ${String(outcome.unavailable)}`);
  }
  return { modules: files.map((file) => ({ file, role: 'production' })), ...facts };
}

export function findingsOf(root: string, policy: Policy = {}): Finding[] {
  return typedFindings(root, MODELLED_DESIGN_RULES, policy);
}

export function factsOfFixture(
  fixture: string,
  options: { files?: Files; manifest?: unknown } = {},
): ProjectFacts {
  const root = createProject({ fixture, ...options });
  try {
    return factsOf(root);
  } finally {
    removeProject(root);
  }
}

export function factsOfFiles(files: Files, options: { manifest?: unknown } = {}): ProjectFacts {
  const root = createProject({ files, manifest: options.manifest });
  try {
    return factsOf(root);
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

export function idsOf(files: Record<string, string>): string[] {
  return factsOfFiles(files).callables.map(({ id }) => id);
}
