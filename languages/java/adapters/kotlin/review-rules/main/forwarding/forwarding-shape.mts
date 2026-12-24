import type { FunctionFact } from '../../typed/kotlin-fact-types.mts';

const SKIPPED_MODIFIERS = new Set([
  'override',
  'operator',
  'infix',
  'inline',
  'open',
  'abstract',
  'actual',
  'expect',
]);

export type Forwarder = FunctionFact & { forward: NonNullable<FunctionFact['forward']> };

function isPlainDeclaration(fn: FunctionFact): boolean {
  return (
    !fn.local &&
    (fn.annotations ?? []).length === 0 &&
    !fn.typeParameters &&
    fn.receiver === undefined &&
    !fn.modifiers.some((modifier) => SKIPPED_MODIFIERS.has(modifier))
  );
}

export function isPlainForwarder(fn: FunctionFact, skippedNames: Set<string>): fn is Forwarder {
  return (
    isPlainDeclaration(fn) &&
    fn.parameters.length > 0 &&
    fn.forward !== undefined &&
    !skippedNames.has(fn.name) &&
    fn.parameters.every(({ vararg, default: hasDefault }) => !(vararg || hasDefault))
  );
}

export function forwardsArguments(fn: Forwarder): boolean {
  const { forward } = fn;
  return (
    forward.arguments.length === fn.parameters.length &&
    forward.arguments.every(
      (argument, index) =>
        !argument.spread &&
        !argument.lambda &&
        argument.text === fn.parameters[index]?.name &&
        (argument.name === undefined || argument.name === fn.parameters[index].name),
    )
  );
}
