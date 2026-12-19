import { readFileSync } from 'node:fs';
import { parseJson } from '../../values/readers.mts';

/** The engine's build-wide settings (`engine::settings::SETTINGS` without `PER_REQUEST`): `true` takes a value. */
export const BUILD_WIDE_SETTINGS: ReadonlyMap<string, boolean> = new Map([
  ['--format', true],
  ['--xpath-rules', true],
  ['--suppress-marker', true],
  ['--jdk', true],
  ['--slow-files', true],
  ['--synthetic-parameter-names', false],
  ['--spotbugs-low-priority', false],
  ['--spotbugs-exact', false],
  ['--deeply-nested-max-depth', true],
]);

/** The settings each family of a module request carries on its own (`engine::request::PER_REQUEST`). */
export const PER_REQUEST_SETTINGS: ReadonlySet<string> = new Set([
  '--errorprone-only',
  '--errorprone-may-report',
  '--errorprone-context-roots',
  '--errorprone-audit-classes',
  '--spotbugs-only',
  '--spotbugs-context-roots',
  '--spotbugs-audit-classes',
  '--xpath-only',
  '--main-roots',
  '--checkreturnvalue-packages',
  '--nullaway-packages',
  '--errorprone-quiet-generated',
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
    if (
      argument === '--debug' ||
      (argument === '--run' && !runFileIsPerRequest(argumentList[at + 1]))
    ) {
      return undefined;
    }
    const takesValue = BUILD_WIDE_SETTINGS.get(argument);
    if (takesValue !== undefined) {
      found.push([argument, takesValue ? argumentList[at + 1] : undefined]);
      skipped = takesValue ? 1 : 0;
    } else if (argument === '--run' || PER_REQUEST_SETTINGS.has(argument)) {
      skipped = 1;
    }
  }
  return found;
}

/** The command line of the build-wide settings, as `java-module` takes them before its name. */
export function buildWideArguments(settings: BuildWide): string[] {
  return settings.flatMap(([flag, value]) => (value === undefined ? [flag] : [flag, value]));
}
