import { createRequire } from 'node:module';
import path from 'node:path';
import type { Rule } from 'eslint';
import { fieldOf, listOf } from '../../../../../../../shared/values/readers.mts';
import { replayedByEngine } from '../../../../eslint-plugin/replay/engine-replay.mts';
import { isReactXRuleOnEngine } from '../react-x/react-x-engine.mts';
import {
  PLAIN_REPLAY,
  withReplayDecoration,
} from '../../../../eslint-plugin/replay/decorations/replay-decoration.mts';

type Conditions = readonly (readonly [string, string])[];
const FROM_19 = 'from-19';
const UNREAD = 'unread';
type ReactLine = typeof FROM_19 | 'before-19' | typeof UNREAD;

const REACT_19 = 'react-major-at-least';
const DETECTED_FALLBACK = '19.3.0';
const MAJOR_19 = 19;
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

function isVersionOnly(own: unknown): boolean {
  return (
    typeof own === 'object' && own !== null && Object.keys(own).every((key) => key === 'version')
  );
}

function settingsVersion(settings: Rule.RuleContext['settings']): string | undefined {
  const own: unknown = settings['react-x'];
  if (own === undefined) {
    return detectedReactVersion();
  }
  if (!isVersionOnly(own)) {
    return undefined;
  }
  const version = fieldOf(own, 'version');
  if (version === undefined || version === '' || version === 'detect') {
    return detectedReactVersion();
  }
  return typeof version === 'string' ? version : undefined;
}

function reactLine(version: string | undefined): ReactLine {
  const parts = VERSION.exec(version ?? '');
  if (parts === null) {
    return UNREAD;
  }
  const [major, minor, patch] = [parts[1], parts[2], parts[3]].map((part) => Number(part ?? 0));
  const from19 =
    major === MAJOR_19
      ? Number(minor) > 0 || Number(patch) > 0 || parts[4] === undefined
      : Number(major) > MAJOR_19;
  return from19 ? FROM_19 : 'before-19';
}

function noSafeDefaults(options: readonly unknown[]): boolean {
  return listOf(fieldOf(options[0], 'safeDefaultProps')).length === 0;
}

function holdsFor(react19: boolean) {
  return (conditions: Conditions): boolean =>
    conditions.every(([kind, value]) => kind === REACT_19 && value === '19' && react19);
}

/** The rule a react-x rule runs as: the engine's replay for the rules the engine answers, the ESLint rule otherwise.
 * `no-unstable-context-value` and `no-unstable-default-props` are replayed only where the engine answers as the
 * ESLint rule would: `react-x` settings that hold nothing but a version string (so no React Compiler mode; other
 * settings, or a value of the wrong type, the plugin validates and may answer differently), no `safeDefaultProps`,
 * and a plain version, which decides whether a provider named as a context counts. Elsewhere the ESLint rule runs. */
export function reactXRuleSource(ruleId: string, rule: Rule.RuleModule): Rule.RuleModule {
  if (!isReactXRuleOnEngine(ruleId)) {
    return rule;
  }
  if (!gatedRules.has(ruleId)) {
    return replayedByEngine(ruleId, rule);
  }
  const gated: Rule.RuleModule = {
    ...rule,
    create(context) {
      const line = reactLine(settingsVersion(context.settings));
      const answered = line !== UNREAD && noSafeDefaults(context.options);
      return answered
        ? replayedByEngine(ruleId, rule, holdsFor(line === FROM_19)).create(context)
        : rule.create(context);
    },
  };
  return withReplayDecoration(gated, ({ options, settings }) => {
    const line = reactLine(settingsVersion(settings));
    if (line === UNREAD || !noSafeDefaults(options)) {
      return undefined;
    }
    return { ...PLAIN_REPLAY, holds: line === FROM_19 ? 'react-19' : 'react-before-19' };
  });
}
