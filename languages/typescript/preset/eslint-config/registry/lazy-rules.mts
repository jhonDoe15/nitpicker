import type { Linter, Rule } from 'eslint';
import { fieldOf, fieldsOf } from '../../../../../shared/values/readers.mts';
import { type LazySource, loadedValue, preloadValue } from './lazy-loading.mts';

const LAZY_SOURCE = Symbol.for('nitpicker.lazy-source');

type Fields = Readonly<Record<string, unknown>>;

/** What the registry knows of a rule without loading it: its `meta` and its other plain fields. */
export type RuleData = { readonly meta?: Fields; readonly fields?: Fields };

/** What the registry knows of a parser without loading it: its plain fields and the names of its methods. */
export type ParserData = { readonly fields?: Fields; readonly methods: readonly string[] };

export type LazyParser = Linter.Parser & {
  readonly parseForESLint: (code: string, options?: unknown) => Linter.ESLintParseResult;
};

type Implementation = { readonly create: (context: Rule.RuleContext) => Rule.RuleListener };

function isImplementation(value: unknown): value is Implementation {
  return (
    typeof value === 'object' &&
    value !== null &&
    typeof Reflect.get(value, 'create') === 'function'
  );
}

function isLazySource(value: unknown): value is LazySource {
  return (
    typeof value === 'object' &&
    value !== null &&
    typeof Reflect.get(value, 'url') === 'string' &&
    typeof Reflect.get(value, 'pick') === 'function'
  );
}

function sourceOf(value: unknown): LazySource | undefined {
  if (typeof value !== 'object' || value === null) {
    return undefined;
  }
  const source: unknown = Reflect.get(value, LAZY_SOURCE);
  return isLazySource(source) ? source : undefined;
}

export function ruleDataOf(value: unknown, decode: (encoded: unknown) => unknown): RuleData {
  const meta = fieldOf(value, 'meta');
  const fields = fieldOf(value, 'fields');
  return {
    ...(meta === undefined ? {} : { meta: fieldsOf(decode(meta)) }),
    ...(fields === undefined ? {} : { fields: fieldsOf(decode(fields)) }),
  };
}

/**
 * A rule whose `meta` and plain fields come from the registry's data, and whose module is loaded only when ESLint
 * first creates it for a file. Copies made with spread keep the source, so `preloadLazy` still finds it.
 */
export function lazyRule(source: LazySource, data: RuleData): Rule.RuleModule {
  const rule = {
    ...data.fields,
    ...(data.meta === undefined ? {} : { meta: data.meta }),
    [LAZY_SOURCE]: source,
    create(context: Rule.RuleContext): Rule.RuleListener {
      const implementation = loadedValue(source);
      if (!isImplementation(implementation)) {
        throw new TypeError(`${source.url} does not hold an ESLint rule`);
      }
      return implementation.create(context);
    },
  };
  return rule;
}

type Method = (...values: unknown[]) => unknown;

function methodOf(value: unknown, name: string): Method | undefined {
  const method: unknown =
    typeof value === 'object' && value !== null ? Reflect.get(value, name) : undefined;
  if (typeof method !== 'function') {
    return undefined;
  }
  return (...values) => {
    const result: unknown = Reflect.apply(method, value, values);
    return result;
  };
}

function lazyParser(source: LazySource, data: ParserData): Fields {
  const methods = data.methods.map((name): [string, Method] => [
    name,
    (...values) => {
      const method = methodOf(loadedValue(source), name);
      if (method === undefined) {
        throw new TypeError(`${source.url} has no ${name}`);
      }
      return method(...values);
    },
  ]);
  return { ...data.fields, ...Object.fromEntries(methods), [LAZY_SOURCE]: source };
}

function isLazyParser(value: unknown): value is LazyParser {
  return typeof fieldOf(value, 'parseForESLint') === 'function';
}

export function policyLazyParser(key: string, source: LazySource, data: ParserData): LazyParser {
  const built = lazyParser(source, data);
  if (!isLazyParser(built)) {
    throw new TypeError(`The registry data of the parser ${key} names no parseForESLint method`);
  }
  return built;
}

/** Gives a rule built around another one, which `inner` returns, that rule's source, so `preloadLazy` finds it. */
export function withLazySourceOf<Wrapper extends object>(
  wrapper: Wrapper,
  inner: () => unknown,
): Wrapper {
  Object.defineProperty(wrapper, LAZY_SOURCE, { get: () => sourceOf(inner()), enumerable: true });
  return wrapper;
}

/** Loads the module behind a lazy rule or parser with `import()` and gives its URL; any other value is left alone. */
export async function preloadLazy(value: unknown): Promise<string | undefined> {
  const source = sourceOf(value);
  if (source === undefined) {
    return undefined;
  }
  await preloadValue(source);
  return source.url;
}
