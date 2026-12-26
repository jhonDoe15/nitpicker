import type { Rule } from 'eslint';
import { ENGINE_FUNCTIONAL_RULES } from './functional-engine.mts';
import { replayedByEngine } from '../replay/engine-replay.mts';
import {
  giveEachInstantiationItsOwnIdentity,
  startIdentityScope,
  type ProgramLike,
} from './recursion-identity.mts';
import { policyPlugin, policyRule } from '../../eslint-config/registry/policy-plugins.mts';
import { fieldOf } from '../../../../../shared/values/readers.mts';

const functional = policyPlugin('eslint-plugin-functional');

const preferImmutableTypes = policyRule('eslint-plugin-functional', 'prefer-immutable-types');

type ImmutableContext = Parameters<typeof preferImmutableTypes.create>[0];
type Listener = (...nodes: never[]) => void;

function isListener(value: unknown): value is Listener {
  return typeof value === 'function';
}

function inOwnIdentityScope(
  program: ProgramLike | undefined,
  listener: Listener,
): (...nodes: unknown[]) => void {
  return (...nodes) => {
    startIdentityScope(program);
    Reflect.apply(listener, undefined, nodes);
  };
}

function isProgramLike(value: unknown): value is ProgramLike {
  return (
    typeof value === 'object' &&
    value !== null &&
    typeof Reflect.get(value, 'getTypeChecker') === 'function'
  );
}

function programOf(context: ImmutableContext): ProgramLike | undefined {
  const program = fieldOf(Reflect.get(context.sourceCode, 'parserServices'), 'program');
  return isProgramLike(program) ? program : undefined;
}

function isImmutableContext(context: unknown): context is ImmutableContext {
  return (
    typeof context === 'object' &&
    context !== null &&
    typeof Reflect.get(context, 'report') === 'function' &&
    Array.isArray(Reflect.get(context, 'options'))
  );
}

function isRuleModule(rule: unknown): rule is Rule.RuleModule {
  return (
    typeof rule === 'object' && rule !== null && typeof Reflect.get(rule, 'create') === 'function'
  );
}

function replayed([name, rule]: readonly [string, unknown]): [string, unknown] {
  const ruleId = `functional/${name}`;
  return [
    name,
    ENGINE_FUNCTIONAL_RULES.has(ruleId) && isRuleModule(rule)
      ? replayedByEngine(ruleId, rule)
      : rule,
  ];
}

/** eslint-plugin-functional with the rules the engine runs replayed from its findings on the files it read. */
export const functionalPlugin = {
  ...functional,
  rules: {
    ...Object.fromEntries(Object.entries(functional.rules).map(replayed)),
    'prefer-immutable-types': replayedByEngine('functional/prefer-immutable-types', {
      ...preferImmutableTypes,
      create(context: unknown): Record<string, (...nodes: unknown[]) => void> {
        if (!isImmutableContext(context)) {
          return {};
        }
        const program = programOf(context);
        giveEachInstantiationItsOwnIdentity(program);
        const listeners = preferImmutableTypes.create(context);
        return Object.fromEntries(
          Object.entries<unknown>(listeners)
            .filter((entry): entry is [string, Listener] => isListener(entry[1]))
            .map(([selector, listener]) => [selector, inOwnIdentityScope(program, listener)]),
        );
      },
    }),
  },
};
