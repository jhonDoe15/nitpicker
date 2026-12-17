export type ReplaySettings = Readonly<Record<string, unknown>>;

/** What a wrapped rule does to the engine's replayed rows: the hints it appends to each message, in order, and, for
 * rules whose rows carry a React version condition, the React line the rows are held against. */
export type ReplayDecoration = {
  readonly suffixes: readonly string[];
  readonly react19?: boolean;
};

export type ReplayGiven = {
  readonly options: readonly unknown[];
  readonly settings: ReplaySettings;
};

export type Decorate = (given: ReplayGiven) => ReplayDecoration | undefined;

const REGISTRY = Symbol.for('nitpicker.replay-decorations');

function isRegistry(value: unknown): value is WeakMap<object, Decorate> {
  return value instanceof WeakMap;
}

function registry(): WeakMap<object, Decorate> {
  const known: unknown = Reflect.get(globalThis, REGISTRY);
  if (isRegistry(known)) {
    return known;
  }
  const created = new WeakMap<object, Decorate>();
  Reflect.set(globalThis, REGISTRY, created);
  return created;
}

export const PLAIN_REPLAY: ReplayDecoration = { suffixes: [] };

/** Records how a rule module's reports of replayed engine rows can be given without running the module: Node then
 * replays those rows for it. A module with no record is left to its JavaScript implementation. The record is kept
 * by module identity, so a wrapper that copies the module drops it unless it records its own. */
export function withReplayDecoration<Rule extends object>(rule: Rule, decorate: Decorate): Rule {
  registry().set(rule, decorate);
  return rule;
}

export function replayDecorationOf(
  rule: unknown,
  given: ReplayGiven,
): ReplayDecoration | undefined {
  if (typeof rule !== 'object' || rule === null) {
    return undefined;
  }
  return registry().get(rule)?.(given);
}

/** The decoration of a wrapper that appends a hint to every message of the rule it wraps. */
export function hintedDecoration(inner: unknown, hint: string): Decorate {
  return (given) => {
    const decoration = replayDecorationOf(inner, given);
    return decoration === undefined
      ? undefined
      : { ...decoration, suffixes: [...decoration.suffixes, hint] };
  };
}

/** Gives a wrapper that changes neither which rows are reported nor their messages the decoration of the rule it
 * wraps, read when asked. */
export function keepingDecoration<Rule extends object>(rule: Rule, inner: () => unknown): Rule {
  return withReplayDecoration(rule, (given) => replayDecorationOf(inner(), given));
}
