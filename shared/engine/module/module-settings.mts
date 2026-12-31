import { readFileSync } from 'node:fs';
import { parseJson } from '../../values/readers.mts';

/** The engine's build-wide settings (`engine::settings::SETTINGS` without `PER_REQUEST`): `true` takes a value. */
export const BUILD_WIDE_SETTINGS: ReadonlyMap<string, boolean> = new Map([
  ['--format', true],
  ['--jdk', true],
  ['--slow-files', true],
  ['--spotbugs-low-priority', false],
  ['--spotbugs-exact', false],
  ['--deeply-nested-max-depth', true],
]);

/**
 * The settings each family of a module request carries on its own (`engine::request::PER_REQUEST`): `true` takes a
 * value.
 */
export const PER_REQUEST_SETTINGS: ReadonlyMap<string, boolean> = new Map([
  ['--checkstyle-modules', true],
  ['--errorprone-only', true],
  ['--errorprone-may-report', true],
  ['--errorprone-context-roots', true],
  ['--errorprone-audit-classes', true],
  ['--spotbugs-only', true],
  ['--spotbugs-context-roots', true],
  ['--spotbugs-audit-classes', true],
  ['--xpath-only', true],
  ['--main-roots', true],
  ['--main-classpath', true],
  ['--checkreturnvalue-packages', true],
  ['--nullaway-packages', true],
  ['--errorprone-quiet-generated', true],
  ['--xpath-rules', true],
  ['--suppress-marker', true],
  ['--synthetic-parameter-names', false],
]);

/** The commands a family of `java-module` can be. */
export const MODULE_COMMANDS: ReadonlySet<string> = new Set([
  'java',
  'cpd',
  'java-structure',
  'java-reuse',
  'java-design-facts',
  'spring-arch',
]);

export type BuildWide = readonly (readonly [string, string | undefined])[];

type RunFile =
  { readonly kind: 'keys'; readonly keys: readonly string[] } | { readonly kind: 'unusable' };

function runFileOf(file: string | undefined): RunFile {
  if (file === undefined) {
    return { kind: 'unusable' };
  }
  try {
    const value = parseJson(readFileSync(file, 'utf8'));
    return typeof value === 'object' && value !== null && !Array.isArray(value)
      ? { kind: 'keys', keys: Object.keys(value) }
      : { kind: 'unusable' };
  } catch {
    return { kind: 'unusable' };
  }
}

function runFileIsPerRequest(file: string | undefined): boolean {
  const runFile = runFileOf(file);
  return (
    runFile.kind === 'keys' && runFile.keys.every((key) => PER_REQUEST_SETTINGS.has(`--${key}`))
  );
}

type Taken =
  | { readonly kind: 'rejected' }
  | {
      readonly kind: 'taken';
      readonly setting: readonly [string, string | undefined] | undefined;
      readonly skip: number;
    };

function cannotBeFamily(argument: string, next: string | undefined): boolean {
  return argument === '--debug' || (argument === '--run' && !runFileIsPerRequest(next));
}

function takenFrom(argument: string, next: string | undefined): Taken {
  if (cannotBeFamily(argument, next)) {
    return { kind: 'rejected' };
  }
  const takesValue = BUILD_WIDE_SETTINGS.get(argument);
  if (takesValue !== undefined) {
    return {
      kind: 'taken',
      setting: [argument, takesValue ? next : undefined],
      skip: takesValue ? 1 : 0,
    };
  }
  return {
    kind: 'taken',
    setting: undefined,
    skip: argument === '--run' || PER_REQUEST_SETTINGS.get(argument) === true ? 1 : 0,
  };
}

/**
 * The build-wide settings a call gives, in order, or undefined when the call cannot be a family: it
 * gives `--debug`, or a `--run` file that sets more than the family's own settings.
 */
export function buildWideOf(argumentList: readonly string[]): BuildWide | undefined {
  const found: [string, string | undefined][] = [];
  let skipped = 0;
  for (const [at, argument] of argumentList.entries()) {
    if (skipped > 0) {
      skipped -= 1;
      continue;
    }
    const taken = takenFrom(argument, argumentList[at + 1]);
    if (taken.kind === 'rejected') {
      return undefined;
    }
    if (taken.setting !== undefined) {
      found.push([...taken.setting]);
    }
    skipped = taken.skip;
  }
  return found;
}

/** The command line of the build-wide settings, as `java-module` takes them before its name. */
export function buildWideArguments(settings: BuildWide): string[] {
  return settings.flatMap(([flag, value]) => (value === undefined ? [flag] : [flag, value]));
}
