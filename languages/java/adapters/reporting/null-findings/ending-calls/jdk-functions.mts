import { escapeRegExp } from '../../../../../../shared/paths/glob.mts';
import type { Resolved } from './class-lineage.mts';

const FUNCTION_PACKAGE = 'java.util.function';
const NOT_A_TYPE = new Set('return throw new case else yield assert instanceof'.split(' '));

const TABLE: readonly (readonly [string, string, string])[] = [
  ['java.lang', 'Runnable', 'run'],
  ['java.util.concurrent', 'Callable', 'call'],
  [FUNCTION_PACKAGE, 'Consumer,BiConsumer,IntConsumer,LongConsumer,DoubleConsumer', 'accept'],
  [FUNCTION_PACKAGE, 'ObjIntConsumer,ObjLongConsumer,ObjDoubleConsumer', 'accept'],
  [FUNCTION_PACKAGE, 'Function,BiFunction,UnaryOperator,BinaryOperator', 'apply'],
  [FUNCTION_PACKAGE, 'IntFunction,LongFunction,DoubleFunction', 'apply'],
  [FUNCTION_PACKAGE, 'Supplier', 'get'],
  [FUNCTION_PACKAGE, 'BooleanSupplier', 'getAsBoolean'],
  [FUNCTION_PACKAGE, 'IntSupplier', 'getAsInt'],
  [FUNCTION_PACKAGE, 'Predicate,BiPredicate,IntPredicate,LongPredicate,DoublePredicate', 'test'],
  [FUNCTION_PACKAGE, 'LongSupplier', 'getAsLong'],
  [FUNCTION_PACKAGE, 'DoubleSupplier', 'getAsDouble'],
  [
    FUNCTION_PACKAGE,
    'ToIntFunction,ToIntBiFunction,IntUnaryOperator,IntBinaryOperator',
    'applyAsInt',
  ],
  [FUNCTION_PACKAGE, 'LongToIntFunction,DoubleToIntFunction', 'applyAsInt'],
  [
    FUNCTION_PACKAGE,
    'ToLongFunction,ToLongBiFunction,LongUnaryOperator,LongBinaryOperator',
    'applyAsLong',
  ],
  [FUNCTION_PACKAGE, 'IntToLongFunction,DoubleToLongFunction', 'applyAsLong'],
  [FUNCTION_PACKAGE, 'ToDoubleFunction,ToDoubleBiFunction,DoubleUnaryOperator', 'applyAsDouble'],
  [
    FUNCTION_PACKAGE,
    'DoubleBinaryOperator,IntToDoubleFunction,LongToDoubleFunction',
    'applyAsDouble',
  ],
];

const FUNCTIONS = new Map(
  TABLE.flatMap(([pkg, names, method]) =>
    names.split(',').map((name) => [name, { full: `${pkg}.${name}`, method }] as const),
  ),
);

/** Any method other than the single abstract one (a default method such as `andThen`, an `Object`
 * method, or a method of a project interface) may return. A `java.lang` type needs no import, so an
 * outside name no single-type import takes is it.
 *
 * Whether calling `name` on a local declared as `declared` runs its lambda: the single abstract method
 * of the JDK functional interface the type resolves to (`resolve` resolves a simple class name). */
export function runsLambda(
  declared: string,
  name: string,
  resolve: (written: string) => Resolved,
): boolean {
  const written = declared.replace(/<[\s\S]*$/u, '').trim();
  const jdk = FUNCTIONS.get(written.slice(written.lastIndexOf('.') + 1));
  if (jdk?.method !== name) {
    return false;
  }
  const target = written.includes('.') ? { outside: [written] } : resolve(written);
  const implicit = jdk.full.startsWith('java.lang.') && 'outside' in target;
  return (
    'outside' in target &&
    (target.outside.includes(jdk.full) || (implicit && target.outside.length > 1))
  );
}

/** Whether the method text assigns and declares the local `id` exactly once, and never takes it as
 * a lambda parameter, so the name means the one lambda everywhere in it. */
export function soleLocal(whole: string, local: string): boolean {
  const id = escapeRegExp(local);
  const assigned = [...whole.matchAll(new RegExp(`(?<![\\w$.])${id}\\s*=(?!=)`, 'gu'))].length;
  const typed = [
    ...whole.matchAll(new RegExp(`(?:(?<![\\w$])([\\w$]+)|(?<!-)[>\\]])\\s+${id}(?![\\w$])`, 'gu')),
  ];
  const parameter = new RegExp(`(?<![\\w$.])${id}\\s*(?:->|[,)][^;{}()]*\\)?\\s*->)`, 'u');
  const declarations = typed.filter((match) => !NOT_A_TYPE.has(match[1] ?? '')).length;
  return assigned === 1 && declarations === 1 && !parameter.test(whole);
}
