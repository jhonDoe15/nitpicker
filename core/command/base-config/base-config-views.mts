import { canonicalRule as untypedCanonicalRule } from '../../../shared/exceptions/rule-names.mts';
import { sameJson as untypedSameJson } from '../../../shared/config.mts';
import {
  DEFAULT_CRAP_SCORE_LIMIT as UNTYPED_DEFAULT_CRAP_SCORE_LIMIT,
  FILE_LIMIT_DEFAULTS as UNTYPED_FILE_LIMIT_DEFAULTS,
  TEST_TIME_DEFAULTS as UNTYPED_TEST_TIME_DEFAULTS,
} from '../../../shared/policy.mts';
import {
  CLASS_LIMIT_DEFAULTS as UNTYPED_CLASS_LIMIT_DEFAULTS,
  FOLDER_DEPTH_DEFAULTS as UNTYPED_FOLDER_DEPTH_DEFAULTS,
} from '../../../shared/project-rules/size-rules.mts';
import type { NitpickerConfig } from '../../../shared/values/config-types.mts';
import { typescriptRuntime } from '../../languages/typescript-runtime.mts';
import { isExceptionEntry } from '../../../shared/hygiene/rules.mts';

export type ExceptionEntry = {
  readonly rule: string;
  readonly function?: string;
  readonly name?: string;
  readonly paths: readonly string[];
  readonly reason?: string;
};

export type LayoutConfig = {
  readonly sourceRoots?: readonly string[];
  readonly testRoots?: readonly string[];
  readonly excludedGlobs?: readonly string[];
  readonly entryPoints?: readonly string[];
  readonly [field: string]: unknown;
};

export type BaseConfig = NitpickerConfig & { readonly layout?: LayoutConfig };

type DefaultLayout = {
  readonly sourceRoots: readonly string[];
  readonly testRoots: readonly string[];
  readonly executedTestRoots: readonly string[];
};

const defaultResolvedLayout: DefaultLayout = typescriptRuntime.defaultResolvedLayout;

export const sourceRoots = defaultResolvedLayout.sourceRoots;
export const testRoots = defaultResolvedLayout.testRoots;
export const executedTestRoots = defaultResolvedLayout.executedTestRoots;
export const builtInExcludedGlobs: readonly string[] = typescriptRuntime.builtInExcludedGlobs;
export const canonicalRule: (rule: string) => string = untypedCanonicalRule;
export const sameJson: (left: unknown, right: unknown) => boolean = untypedSameJson;

const DEFAULT_LANGUAGE = 'typescript';
const DEPTH_LANGUAGES: Readonly<Record<string, keyof typeof UNTYPED_FOLDER_DEPTH_DEFAULTS>> = {
  typescript: DEFAULT_LANGUAGE,
  javascript: DEFAULT_LANGUAGE,
  java: 'java',
  kotlin: 'java',
  python: 'python',
  go: 'go',
};

export function thresholdDefaults(
  preset: string = DEFAULT_LANGUAGE,
): Readonly<Record<string, number>> {
  return {
    crapLimit: UNTYPED_DEFAULT_CRAP_SCORE_LIMIT,
    ...UNTYPED_FILE_LIMIT_DEFAULTS,
    ...UNTYPED_TEST_TIME_DEFAULTS,
    ...UNTYPED_CLASS_LIMIT_DEFAULTS,
    folderDepth: UNTYPED_FOLDER_DEPTH_DEFAULTS[DEPTH_LANGUAGES[preset] ?? DEFAULT_LANGUAGE],
  };
}

export function exceptionEntries(list: readonly unknown[]): readonly ExceptionEntry[];
export function exceptionEntries(
  list: readonly unknown[] | undefined,
): readonly ExceptionEntry[] | undefined;
export function exceptionEntries(
  list: readonly unknown[] | undefined,
): readonly ExceptionEntry[] | undefined {
  return list?.filter(isExceptionEntry);
}

export function thresholdsOf(
  thresholds: Readonly<Record<string, unknown>> | undefined,
): Readonly<Record<string, number>> | undefined {
  return thresholds === undefined
    ? undefined
    : Object.fromEntries(
        Object.entries(thresholds).flatMap(([key, value]) =>
          typeof value === 'number' ? [[key, value]] : [],
        ),
      );
}
