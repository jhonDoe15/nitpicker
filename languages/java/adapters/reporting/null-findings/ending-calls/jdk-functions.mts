import type { Resolved } from './class-lineage.mts';

const NOT_A_TYPE = new Set('return throw new case else yield assert instanceof'.split(' '));

const TABLE: readonly (readonly [string, string, string])[] = [
  ['java.lang', 'Runnable', 'run'],
  ['java.util.concurrent', 'Callable', 'call'],
  ['java.util.function', 'Consumer,BiConsumer,IntConsumer,LongConsumer,DoubleConsumer', 'accept'],
  ['java.util.function', 'ObjIntConsumer,ObjLongConsumer,ObjDoubleConsumer', 'accept'],
  ['java.util.function', 'Function,BiFunction,UnaryOperator,BinaryOperator', 'apply'],
  ['java.util.function', 'IntFunction,LongFunction,DoubleFunction', 'apply'],
  ['java.util.function', 'Supplier', 'get'],
  ['java.util.function', 'BooleanSupplier', 'getAsBoolean'],
  ['java.util.function', 'IntSupplier', 'getAsInt'],
  [
    'java.util.function',
    'Predicate,BiPredicate,IntPredicate,LongPredicate,DoublePredicate',
    'test',
  ],
  ['java.util.function', 'LongSupplier', 'getAsLong'],
  ['java.util.function', 'DoubleSupplier', 'getAsDouble'],
  [
    'java.util.function',
    'ToIntFunction,ToIntBiFunction,IntUnaryOperator,IntBinaryOperator',
    'applyAsInt',
  ],
  ['java.util.function', 'LongToIntFunction,DoubleToIntFunction', 'applyAsInt'],
  [
    'java.util.function',
    'ToLongFunction,ToLongBiFunction,LongUnaryOperator,LongBinaryOperator',
    'applyAsLong',
  ],
  ['java.util.function', 'IntToLongFunction,DoubleToLongFunction', 'applyAsLong'],
  [
    'java.util.function',
    'ToDoubleFunction,ToDoubleBiFunction,DoubleUnaryOperator',
    'applyAsDouble',
  ],
  [
    'java.util.function',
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
export function soleLocal(whole: string, id: string): boolean {
  const assigned = [...whole.matchAll(new RegExp(`(?<![\\w$.])${id}\\s*=(?!=)`, 'gu'))].length;
  const typed = [
    ...whole.matchAll(new RegExp(`(?:(?<![\\w$])([\\w$]+)|(?<!-)[>\\]])\\s+${id}(?![\\w$])`, 'gu')),
  ];
  const parameter = new RegExp(`(?<![\\w$.])${id}\\s*(?:->|[,)][^;{}()]*\\)?\\s*->)`, 'u');
  const declarations = typed.filter((match) => !NOT_A_TYPE.has(match[1] ?? '')).length;
  return assigned === 1 && declarations === 1 && !parameter.test(whole);
}
