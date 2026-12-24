import path from 'node:path';
import type TypeScript from 'typescript';
import { isRecord as untypedIsRecord } from '../../../shared/rules/facts/shape/checks.mts';
import { fieldOf, fieldsOf, listOf } from '../../../shared/values/readers.mts';

type CompilerOptions = TypeScript.CompilerOptions;

const isRecord: (value: unknown) => boolean = untypedIsRecord;

const REMOVED_ENUM_VALUES: Readonly<Record<string, ReadonlySet<unknown>>> = {
  target: new Set([1]),
  module: new Set([2, 3, 4]),
  moduleResolution: new Set([1, 2]),
};
const REMOVED_FALSE_OPTIONS = ['esModuleInterop', 'allowSyntheticDefaultImports', 'alwaysStrict'];
const REMOVED_OPTIONS = ['downlevelIteration', 'outFile', 'out'];
export const REMOVED_IN_5_5 = [
  'charset',
  'importsNotUsedAsValues',
  'keyofStringsOnly',
  'noImplicitUseStrict',
  'noStrictGenericChecks',
  'out',
  'preserveValueImports',
  'suppressExcessPropertyErrors',
  'suppressImplicitAnyIndexErrors',
];
export const ADDED_IN_7 = [
  'checkers',
  'deduplicatePackages',
  'disableDynamicImportExtensionRewriting',
  'pprofDir',
  'quiet',
  'singleThreaded',
];
const ADDED_OPTIONS = new Set(ADDED_IN_7);
const UNKNOWN_OPTION_CODES = new Set([5023, 5025]);
const UNKNOWN_OPTION = /^Unknown compiler option '([^']+)'/u;
const UNMAPPED_OPTIONS = new Set(['module', 'outFile', 'out']);
const LOWEST_TARGET = 'ES2015';

export type Typescript7Overrides = {
  readonly set: Readonly<Record<string, unknown>>;
  readonly unset: readonly string[];
};

export function knownToTypescript7(
  ts: Pick<typeof TypeScript, 'flattenDiagnosticMessageText'>,
  errors: readonly TypeScript.Diagnostic[],
): TypeScript.Diagnostic[] {
  return errors.filter(({ code, messageText }) => {
    const message = ts.flattenDiagnosticMessageText(messageText, '\n');
    const option = UNKNOWN_OPTION_CODES.has(code) ? UNKNOWN_OPTION.exec(message)?.[1] : undefined;
    return option === undefined || !ADDED_OPTIONS.has(option);
  });
}

export function removedOptions(options: CompilerOptions): string[] {
  return [
    ...Object.entries(REMOVED_ENUM_VALUES)
      .filter(([option, values]) => values.has(options[option]))
      .map(([option]) => option),
    ...REMOVED_FALSE_OPTIONS.filter((option) => options[option] === false),
    ...REMOVED_OPTIONS.filter((option) => options[option] !== undefined),
  ];
}

/** Whether TypeScript 7 refuses these options and no override can express them, so an older compiler has to run. */
export function refusedByTypescript7(options: CompilerOptions): boolean {
  return removedOptions(options).some((name) => UNMAPPED_OPTIONS.has(name));
}

export function optionOverrides(options: CompilerOptions): Typescript7Overrides | undefined {
  const removed = removedOptions(options);
  const hasBaseUrl = baseUrlOf(options) !== undefined;
  if ((removed.length === 0 && !hasBaseUrl) || refusedByTypescript7(options)) {
    return undefined;
  }
  return {
    set: {
      ...baseUrlPaths(options),
      ...(removed.includes('target') ? { target: LOWEST_TARGET } : {}),
    },
    unset: [...(hasBaseUrl ? ['baseUrl'] : []), ...removed.filter((name) => name !== 'target')],
  };
}

export function baseUrlOf(options: CompilerOptions): string | undefined {
  const baseUrl = fieldOf(options, 'baseUrl');
  return typeof baseUrl === 'string' ? baseUrl : undefined;
}

export function baseUrlPaths(options: CompilerOptions): Readonly<Record<string, unknown>> {
  const baseUrl = baseUrlOf(options);
  return baseUrl === undefined ? {} : absolutePaths(baseUrl, options.paths);
}

function absolutePaths(baseUrl: string, paths: unknown): Readonly<Record<string, unknown>> {
  if (paths !== undefined && !isRecord(paths)) {
    return {};
  }
  const mapped = Object.fromEntries(
    Object.entries(fieldsOf(paths)).map(([pattern, targets]) => [
      pattern,
      Array.isArray(targets) ? targets.map((target) => absoluteTarget(baseUrl, target)) : targets,
    ]),
  );
  return { paths: { ...mapped, '*': withBareLookup(mapped['*'], absoluteTarget(baseUrl, '*')) } };
}

function withBareLookup(targets: unknown, bareTarget: unknown): unknown {
  if (targets === undefined) {
    return [bareTarget];
  }
  return Array.isArray(targets) ? [...listOf(targets), bareTarget] : targets;
}

function absoluteTarget(baseUrl: string, target: unknown): unknown {
  return typeof target === 'string' ? path.resolve(baseUrl, target).replaceAll('\\', '/') : target;
}
