import { readFileSync } from 'node:fs';
import path from 'node:path';
import { listOf, requiredFields, requiredText } from '../../json/fields.mts';
import {
  PRESET_IDS,
  PRESET_DESCRIPTORS,
  type PresetId,
} from '../../../shared/languages/presets.mts';
import type { ComputedImportReview, Reader } from '../graph/import-graph.mts';

export type Language = Exclude<PresetId, 'typescript' | 'javascript'>;
export const LANGUAGES: readonly Language[] = PRESET_IDS.filter(
  (id): id is Language => PRESET_DESCRIPTORS[id].language !== 'typescript',
);

export type Rule = {
  readonly id: string;
  readonly paths: readonly string[];
  readonly tests?: readonly string[];
  readonly suite?: Language;
  readonly workflow?: string;
  readonly none?: true;
  readonly reason: string;
};

type GatedEdge = { readonly from: string; readonly to: string };

/**
 * Edges into a language that only its own end-to-end suites follow: the importing file reaches
 * the language only when a project of its presets runs. A test of another suite still follows
 * them when it imports a file under `language` itself, as a test that runs several languages does.
 */
export type LanguageGate = {
  readonly language: string;
  readonly suites: readonly Language[];
  readonly edges: readonly GatedEdge[];
  readonly reason: string;
};

export type Areas = {
  readonly runAll: readonly string[];
  readonly runAllRoots: readonly string[];
  /** Files that only some suites load, with those suites. */
  readonly setupFiles: Readonly<Record<string, readonly Language[]>>;
  readonly rules: readonly Rule[];
  /** The reviewed import() and require() calls whose specifier is computed. */
  readonly computedImports?: readonly ComputedImportReview[];
  readonly languageGates?: readonly LanguageGate[];
};

/** Where the repository's files and rules come from; tests replace both. */
export type Options = {
  readonly read?: Reader;
  readonly areas?: Areas;
};

const REVIEW_KINDS = ['project-files', 'package', 'not-a-call', 'repo-files', 'unclear'] as const;
const AREAS_FILE = 'scripts/ci/test-areas.json';

export const REPOSITORY = path.resolve(import.meta.dirname, '../../..');

/** The absolute path of a repository file; a path that leaves the repository is refused. */
export function repositoryPath(file: string): string {
  const resolved = path.resolve(REPOSITORY, file);
  const relative = path.relative(REPOSITORY, resolved);
  if (relative.startsWith('..') || path.isAbsolute(relative)) {
    throw new Error(`${file} is outside the repository`);
  }
  return resolved;
}

export function readFromDisk(file: string): string {
  return readFileSync(repositoryPath(file), 'utf8');
}

/** One value per language, so that a new language cannot be forgotten by a caller. */
export function byLanguage<T>(pick: (language: Language) => T): Record<Language, T> {
  return {
    java: pick('java'),
    python: pick('python'),
    kotlin: pick('kotlin'),
    go: pick('go'),
    rust: pick('rust'),
  };
}

function languageOf(value: unknown): Language {
  const language = LANGUAGES.find((candidate) => candidate === value);
  if (language === undefined) {
    throw new Error(`${AREAS_FILE}: ${String(value)} is not a language`);
  }
  return language;
}

function textsOf(value: unknown, what: string): string[] {
  return listOf(value).map((entry) => requiredText(entry, what));
}

function parseRule(value: unknown): Rule {
  const { id, paths, tests, suite, workflow, none, reason } = requiredFields(value, 'a rule');
  return {
    id: requiredText(id, 'a rule id'),
    paths: textsOf(paths, 'the paths of a rule'),
    reason: requiredText(reason, 'the reason of a rule'),
    ...(tests === undefined ? {} : { tests: textsOf(tests, 'the tests of a rule') }),
    ...(suite === undefined ? {} : { suite: languageOf(suite) }),
    ...(workflow === undefined ? {} : { workflow: requiredText(workflow, 'a rule workflow') }),
    ...(none === undefined ? {} : { none: true as const }),
  };
}

function parseReview(value: unknown): ComputedImportReview {
  const { file, kind, calls, loads, reason } = requiredFields(value, 'a computed import review');
  const known = REVIEW_KINDS.find((candidate) => candidate === kind);
  if (known === undefined) {
    throw new Error(`${AREAS_FILE}: ${String(kind)} is not a computed import review kind`);
  }
  return {
    file: requiredText(file, 'the file of a review'),
    kind: known,
    calls: textsOf(calls, 'the calls of a review'),
    reason: requiredText(reason, 'the reason of a review'),
    ...(loads === undefined ? {} : { loads: textsOf(loads, 'the loads of a review') }),
  };
}

function parseSetupFiles(value: unknown): Record<string, Language[]> {
  return Object.fromEntries(
    Object.entries(requiredFields(value, 'setupFiles')).map(([file, languages]) => [
      file,
      textsOf(languages, 'the suites of a setup file').map(languageOf),
    ]),
  );
}

function parseEdge(value: unknown): GatedEdge {
  const { from, to } = requiredFields(value, 'a gated edge');
  return { from: requiredText(from, 'the importer of an edge'), to: requiredText(to, 'an import') };
}

function parseGate(value: unknown): LanguageGate {
  const { language, suites, edges, reason } = requiredFields(value, 'a language gate');
  return {
    language: requiredText(language, 'the language folder of a gate'),
    suites: textsOf(suites, 'the suites of a gate').map(languageOf),
    edges: listOf(edges).map(parseEdge),
    reason: requiredText(reason, 'the reason of a gate'),
  };
}

/** The rules of a parsed test-areas.json; an unknown language or review kind throws. */
export function parseAreas(value: unknown): Areas {
  const { runAll, runAllRoots, setupFiles, rules, computedImports, languageGates } = requiredFields(
    value,
    AREAS_FILE,
  );
  return {
    runAll: textsOf(runAll, 'runAll'),
    runAllRoots: textsOf(runAllRoots, 'runAllRoots'),
    setupFiles: parseSetupFiles(setupFiles),
    rules: listOf(rules).map(parseRule),
    ...(computedImports === undefined
      ? {}
      : { computedImports: listOf(computedImports).map(parseReview) }),
    ...(languageGates === undefined ? {} : { languageGates: listOf(languageGates).map(parseGate) }),
  };
}

/** The rules of test-areas.json. */
export function loadAreas(): Areas {
  const parsed: unknown = JSON.parse(readFromDisk(AREAS_FILE));
  return parseAreas(parsed);
}

export function validateRules(rules: readonly Rule[]): void {
  for (const rule of rules) {
    const kinds = [rule.tests, rule.suite, rule.workflow, rule.none].filter(
      (kind) => kind !== undefined,
    );
    if (kinds.length !== 1 || rule.paths.length === 0 || rule.reason === '') {
      throw new Error(
        `rule ${rule.id} needs paths, a reason and exactly one of tests, suite, workflow, none`,
      );
    }
  }
}

export function validateReviews(reviews: readonly ComputedImportReview[]): void {
  for (const review of reviews) {
    const loads = review.loads ?? [];
    if (
      !REVIEW_KINDS.some((kind) => kind === review.kind) ||
      review.calls.length === 0 ||
      review.reason === '' ||
      (review.kind === 'repo-files') !== loads.length > 0
    ) {
      throw new Error(
        `the computed import review of ${review.file} needs a known kind, calls, a reason, and loads exactly when it is repo-files`,
      );
    }
  }
}
