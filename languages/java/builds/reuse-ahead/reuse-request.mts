import { createHash } from 'node:crypto';
import { readFileSync } from 'node:fs';
import {
  pathInside as untypedPathInside,
  projectSourceFiles as untypedProjectSourceFiles,
} from '../../adapters/review-rules/java-sources.mts';
import { publishedOf } from '../../adapters/reuse/jvm-reuse-facts.mts';
import {
  fieldOf,
  fieldsOf,
  listOf,
  optionalText,
  textOf,
  textsOf,
} from '../../../../shared/values/readers.mts';
import { callUntyped, type JavaPolicy } from '../../adapters/typed/java-values.mts';
import { configFiles } from './stamps/config-files.mts';

type ReuseProject = {
  readonly qualifier: string;
  readonly sourceRoots: readonly string[];
  readonly kotlinSourceRoots: readonly string[];
  readonly kotlinExcludedFiles: readonly string[];
  readonly published: boolean;
};
type ReuseRun = {
  readonly projects: readonly ReuseProject[];
  readonly kotlin: boolean;
  readonly policy: JavaPolicy;
};
type ReuseRequest = ReuseRun & { readonly projectRoot: string };
type WideInputs = {
  readonly projects: readonly unknown[];
  readonly kotlin: boolean;
  readonly policy: JavaPolicy;
};
/** The inputs of the source-only review rules, as a review request carries them. */
export type ReviewInputs = WideInputs & { readonly projectRoot: string };

export const REUSE_PART = 'reuse';
export const REVIEW_PART = 'review';

const pathInside: (root: string, file: string) => string = untypedPathInside;

function reuseProject(project: unknown, kotlin: boolean): ReuseProject {
  const published = fieldOf(project, 'published');
  return {
    qualifier: optionalText(fieldOf(project, 'qualifier')) ?? '',
    sourceRoots: textsOf(fieldOf(project, 'sourceRoots')),
    kotlinSourceRoots: kotlin ? textsOf(fieldOf(project, 'kotlinSourceRoots')) : [],
    kotlinExcludedFiles: textsOf(fieldOf(project, 'kotlinExcludedFiles')),
    published:
      typeof published === 'boolean'
        ? published
        : publishedOf(optionalText(fieldOf(project, 'reportRoot'))),
  };
}

export function reusePolicy(policy: JavaPolicy): JavaPolicy {
  return {
    exclude: policy.exclude,
    exceptions: policy.exceptions,
    baseline: { snapshot: fieldOf(policy['baseline'], 'snapshot') },
    baselineRoot: policy.baselineRoot,
    baselineMovesFile: policy.baselineMovesFile,
    analyzeGeneratedSources: policy.analyzeGeneratedSources === true,
    engineSetting: policy.engineSetting,
  };
}

export function reuseRequest(
  projectRoot: string,
  { projects, kotlin, policy }: WideInputs,
): string {
  return JSON.stringify({
    part: REUSE_PART,
    projectRoot,
    kotlin,
    projects: projects.map((project) => reuseProject(project, kotlin)),
    policy: reusePolicy(policy),
  });
}

/**
 * The only policy options the review rules read (`mainSourceTexts` and its siblings). The
 * in-process run gets the same subset, so a rule that starts reading another option sees it
 * missing in both runs rather than only in the ahead one.
 */
export function reviewPolicy(policy: JavaPolicy): JavaPolicy {
  return { exclude: policy.exclude, neverReturns: policy['neverReturns'] };
}

function isPlainObject(value: object): boolean {
  const prototype: unknown = Object.getPrototypeOf(value);
  return prototype === Object.prototype || prototype === null;
}

type Pending = { readonly value: unknown; readonly inArray: boolean };

function readsBackAlone({ value, inArray }: Pending): boolean {
  if (value === undefined) {
    return !inArray;
  }
  if (typeof value === 'number') {
    return Number.isFinite(value);
  }
  if (typeof value === 'object' && value !== null) {
    return Array.isArray(value) || isPlainObject(value);
  }
  return value === null || typeof value === 'string' || typeof value === 'boolean';
}

function partsOf(value: unknown): Pending[] {
  if (Array.isArray(value)) {
    return value.map((entry: unknown) => ({ value: entry, inArray: true }));
  }
  return typeof value === 'object' && value !== null
    ? Object.values(value).map((entry: unknown) => ({ value: entry, inArray: false }))
    : [];
}

export function survivesJson(value: unknown): boolean {
  const pending: Pending[] = [{ value, inArray: false }];
  for (const next of pending) {
    if (!readsBackAlone(next)) {
      return false;
    }
    for (const part of partsOf(next.value)) {
      pending.push(part);
    }
  }
  return true;
}

/**
 * The request for the review rules computed ahead: the same request as the reuse part, with
 * `part` set to review and the projects kept whole, since some rules read test roots. Undefined
 * when an input would not survive JSON, so the caller computes in-process with the real values.
 */
export function reviewRequest(
  projectRoot: string,
  { projects, kotlin, policy }: WideInputs,
): string | undefined {
  const request = {
    part: REVIEW_PART,
    projectRoot,
    kotlin,
    projects,
    policy: reviewPolicy(policy),
  };
  return survivesJson(request) ? JSON.stringify(request) : undefined;
}

/** The inputs of a review request, or undefined for a request of another part. */
export function reviewInputsOf(request: string): ReviewInputs | undefined {
  const parsed: unknown = JSON.parse(request);
  if (fieldOf(parsed, 'part') !== REVIEW_PART) {
    return undefined;
  }
  return {
    projectRoot: textOf(fieldOf(parsed, 'projectRoot')),
    kotlin: fieldOf(parsed, 'kotlin') === true,
    projects: listOf(fieldOf(parsed, 'projects')),
    policy: fieldsOf(fieldOf(parsed, 'policy')),
  };
}

/** The part a request computes, which keys which runs replace each other. */
export function partOf(request: string): string {
  return textOf(fieldOf(JSON.parse(request), 'part'));
}

export function requestOf(request: string): ReuseRequest {
  const parsed: unknown = JSON.parse(request);
  const kotlin = fieldOf(parsed, 'kotlin') === true;
  return {
    projectRoot: textOf(fieldOf(parsed, 'projectRoot')),
    kotlin,
    projects: listOf(fieldOf(parsed, 'projects')).map((project) => reuseProject(project, kotlin)),
    policy: fieldsOf(fieldOf(parsed, 'policy')),
  };
}

function sourceFileNames(
  projectRoot: string,
  options: Parameters<typeof untypedProjectSourceFiles>[1],
): string[] {
  return [...untypedProjectSourceFiles(projectRoot, options).keys()];
}

function sourceFiles(
  projectRoot: string,
  { projects, kotlin, policy }: WideInputs,
  test: boolean,
): string[] {
  return textsOf(
    callUntyped(sourceFileNames, projectRoot, {
      projects,
      kotlin,
      exclude: textsOf(policy.exclude),
      test,
    }),
  );
}

/**
 * A hash of each source an ahead run read, to drop a result whose sources changed after it ran:
 * the main sources, and for the review part the test sources and the Spring config files too. A part
 * that starts after the build has none, since nothing writes sources any more.
 */
export function sourceStamps(request: string): Record<string, string> {
  if (![REUSE_PART, REVIEW_PART].includes(partOf(request))) {
    return {};
  }
  const review = reviewInputsOf(request);
  const inputs = review ?? requestOf(request);
  const { projectRoot } = inputs;
  const files = [
    ...sourceFiles(projectRoot, inputs, false),
    ...(review === undefined
      ? []
      : [...sourceFiles(projectRoot, inputs, true), ...configFiles(projectRoot, inputs.projects)]),
  ];
  return Object.fromEntries(
    files.map((file) => [
      file,
      createHash('sha256')
        .update(readFileSync(pathInside(projectRoot, file)))
        .digest('base64'),
    ]),
  );
}
