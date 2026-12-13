import { createRequire } from 'node:module';
import path from 'node:path';
import type { Rule } from 'eslint';
import { fieldOf, listOf } from '../../../../../../../shared/values/readers.mts';
import { replayedByEngine } from '../../../../eslint-plugin/replay/engine-replay.mts';

type Conditions = readonly (readonly [string, string])[];

const REACT_19 = 'react-major-at-least';
const DETECTED_FALLBACK = '19.3.0';
const VERSION = /^(\d+)(?:\.(\d+)(?:\.(\d+)(-[\da-z-]+(?:\.[\da-z-]+)*)?)?)?$/iu;
const gatedRules = new Set([
  'react-x/no-unstable-context-value',
  'react-x/no-unstable-default-props',
]);

function detectedReactVersion(): string {
  try {
    const found: unknown = createRequire(process.cwd() + path.sep)('react');
    const version = fieldOf(found, 'version');
    return typeof version === 'string' ? version : DETECTED_FALLBACK;
  } catch {
    return DETECTED_FALLBACK;
  }
}

/** The version the plugin reads, when its settings hold nothing but a version string: other settings, or a value of
 * the wrong type, the plugin validates and may answer differently, so the ESLint rule answers for them. */
function settingsVersion(settings: Rule.RuleContext['settings']): string | undefined {
  const own: unknown = settings['react-x'];
  if (own === undefined) {
    return detectedReactVersion();
  }
  if (
    typeof own !== 'object' ||
    own === null ||
    Object.keys(own).some((key) => key !== 'version')
  ) {
    return undefined;
  }
  const version = fieldOf(own, 'version');
  if (version === undefined || version === '' || version === 'detect') {
    return detectedReactVersion();
  }
  return typeof version === 'string' ? version : undefined;
}

function fromReact19(version: string | undefined): boolean | undefined {
  const parts = VERSION.exec(version ?? '');
  if (parts === null) {
    return undefined;
  }
  const [major, minor, patch] = [parts[1], parts[2], parts[3]].map((part) => Number(part ?? 0));
  if (major !== 19) {
    return Number(major) > 19;
  }
  return Number(minor) > 0 || Number(patch) > 0 || parts[4] === undefined;
}

function noSafeDefaults(options: readonly unknown[]): boolean {
  return listOf(fieldOf(options[0], 'safeDefaultProps')).length === 0;
}

function holdsFor(react19: boolean) {
  return (conditions: Conditions): boolean =>
    conditions.every(([kind, value]) => kind === REACT_19 && value === '19' && react19);
}

/** Replays the engine's `no-unstable-context-value` and `no-unstable-default-props` where the engine answers as the
 * ESLint rule would: `react-x` settings that set at most the version (so no React Compiler mode), no
 * `safeDefaultProps`, and a plain version, which decides whether a provider named as a context counts. Elsewhere
 * the ESLint rule runs. */
export function unstableValuesReplayed(ruleId: string, rule: Rule.RuleModule): Rule.RuleModule {
  if (!gatedRules.has(ruleId)) {
    return replayedByEngine(ruleId, rule);
  }
  return {
    ...rule,
    create(context) {
      const react19 = fromReact19(settingsVersion(context.settings));
      const answered = react19 !== undefined && noSafeDefaults(context.options);
      return answered
        ? replayedByEngine(ruleId, rule, holdsFor(react19)).create(context)
        : rule.create(context);
    },
  };
}
