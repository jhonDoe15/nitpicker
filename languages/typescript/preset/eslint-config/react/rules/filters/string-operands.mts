import type { ParserServicesWithTypeInformation } from '@typescript-eslint/utils';
import type { Rule } from 'eslint';
import type TypeScript from 'typescript';
import { appendAll } from '../../../../../../../shared/lists/lists.mts';
import { withReportFilter } from '../../../typed/rule-views.mts';
import { isNode } from '../../../../eslint-plugin/rules/typed/node-views.mts';
import { ts } from '../../../../eslint-plugin/rules/typed/typescript-views.mts';
import { REACT_PLATFORM_SETTING } from '../third-party-rules.mts';

const STRING_VERSION = '17.0.0';
const QUIET_PARTS =
  ts.TypeFlags.StringLike |
  ts.TypeFlags.BooleanLike |
  ts.TypeFlags.Null |
  ts.TypeFlags.Undefined |
  ts.TypeFlags.Void |
  ts.TypeFlags.Never;

type Services = ParserServicesWithTypeInformation;
type Settings = Rule.RuleContext['settings'];

function isTyped(services: unknown): services is Services {
  return (
    typeof services === 'object' &&
    services !== null &&
    'program' in services &&
    services.program !== null &&
    services.program !== undefined &&
    'getTypeAtLocation' in services
  );
}

function isTypeParameter(type: TypeScript.Type): boolean {
  return (type.flags & ts.TypeFlags.TypeParameter) !== 0;
}

function isStringPart(type: TypeScript.Type): boolean {
  return type.isIntersection()
    ? type.types.some((part) => (part.flags & ts.TypeFlags.StringLike) !== 0)
    : (type.flags & QUIET_PARTS) !== 0;
}

function rendersNothingVisible(checker: TypeScript.TypeChecker, type: TypeScript.Type): boolean {
  const pending = [type];
  for (const part of pending) {
    const resolved = isTypeParameter(part) ? checker.getBaseConstraintOfType(part) : part;
    if (resolved === undefined || isTypeParameter(resolved)) {
      return false;
    }
    if (resolved.isUnion()) {
      appendAll(pending, resolved.types);
    } else if (!isStringPart(resolved)) {
      return false;
    }
  }
  return true;
}

function isStringOperand(context: Rule.RuleContext, node: unknown): boolean {
  const services: unknown = context.sourceCode.parserServices;
  return (
    isTyped(services) &&
    isNode(node) &&
    rendersNothingVisible(services.program.getTypeChecker(), services.getTypeAtLocation(node))
  );
}

type SettingsCache = WeakMap<Settings, Settings>;

function settingsReportingStrings(stringSettings: SettingsCache, settings: Settings): Settings {
  const cached = stringSettings.get(settings);
  if (cached !== undefined) {
    return cached;
  }
  const reactSettings: unknown = settings['react-x'];
  const derived = {
    ...settings,
    'react-x': {
      ...(typeof reactSettings === 'object' ? reactSettings : {}),
      version: STRING_VERSION,
    },
  };
  stringSettings.set(settings, derived);
  return derived;
}

function reportingStrings(cache: SettingsCache, context: Rule.RuleContext): Rule.RuleContext {
  const derived: unknown = Object.create(context, {
    settings: { value: settingsReportingStrings(cache, context.settings) },
  });
  return isContext(derived) ? derived : context;
}

function isContext(value: unknown): value is Rule.RuleContext {
  return typeof value === 'object' && value !== null && 'report' in value;
}

export function stringsByPlatform(rule: Rule.RuleModule): Rule.RuleModule {
  const webRule = withReportFilter(
    rule,
    (context) => (descriptor) =>
      'node' in descriptor && isStringOperand(context, descriptor.node) ? undefined : descriptor,
  );
  const cache: SettingsCache = new WeakMap();
  return {
    ...rule,
    create(context) {
      const platform = context.settings[REACT_PLATFORM_SETTING];
      if (platform === 'native') {
        return rule.create(reportingStrings(cache, context));
      }
      return platform === 'web' ? webRule.create(context) : rule.create(context);
    },
  };
}
