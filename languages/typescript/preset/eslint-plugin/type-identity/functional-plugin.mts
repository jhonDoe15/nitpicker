import type { Rule } from 'eslint';
import functional from 'eslint-plugin-functional';
import { ENGINE_FUNCTIONAL_RULES } from './functional-engine.mts';
import { replayedByEngine } from '../replay/engine-replay.mts';
import {
  giveEachInstantiationItsOwnIdentity,
  startIdentityScope,
  type ProgramLike,
} from './recursion-identity.mts';

const preferImmutableTypes = functional.rules['prefer-immutable-types'];

type ImmutableContext = Parameters<typeof preferImmutableTypes.create>[0];
function inOwnIdentityScope(
  program: ProgramLike | undefined,
  listener: (node: never) => void,
): (...nodes: unknown[]) => void {
  return (...nodes) => {
    startIdentityScope(program);
    Reflect.apply(listener, undefined, nodes);
  };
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
        const program = context.sourceCode.parserServices?.program ?? undefined;
        giveEachInstantiationItsOwnIdentity(program);
        const listeners = preferImmutableTypes.create(context);
        return Object.fromEntries(
          Object.entries(listeners).flatMap(([selector, listener]) =>
            listener === undefined ? [] : [[selector, inOwnIdentityScope(program, listener)]],
          ),
        );
      },
    }),
  },
};
