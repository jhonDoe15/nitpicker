import { lastOf } from '../../../../../shared/lists/lists.mts';
import { matchingClose } from '../../../../../shared/source-text/brackets/matching-close.mts';
import { declaredTypes } from '../types/declared-types.mts';
import type { SourceView } from '../log-forging/evidence/method-headers.mts';

const LAZY = /\bif\s*\(\s*(?:[\w$]+\.)?([\w$]+)\s*==\s*null\s*\)\s*\{/gu;
const ASSIGNMENT = /^\s*(?:[\w$]+\.)?([\w$]+)\s*=(?!=)([^;]+);\s*$/u;
const COMMENTS = /("(?:[^"\\]|\\.)*")|\/\/[^\r\n]*|\/\*[\s\S]*?\*\//gu;
const BOXED = new Set('String Integer Long Short Byte Boolean Character Float Double'.split(' '));
const LITERAL = String.raw`(?:"(?:[^"\\]|\\.)*"|-?\d[\w.]*|true|false|[A-Z][\w$]*(?:\.[A-Z][A-Z0-9_]*)+)`;
const LITERALS = new RegExp(String.raw`^${LITERAL}(?:\s*,\s*${LITERAL})*$`, 'u');
const CONVERSION = /^([A-Z]\w*)\.(valueOf|parse[A-Z]\w*|getInteger|getLong|getBoolean)\((.+)\)$/su;
const READERS = /^get(?:String|Int|Integer|Long|Boolean|Property|RequiredProperty)?$/u;
const SYSTEM = /^System\.(?:getProperty|getenv)\((.+)\)$/su;
const GETTER = /^([\w$]+)\.(get\w*)\((.+)\)$/su;
const RESOLVERS = new Set([
  'Properties',
  'PropertyResolver',
  'Environment',
  'ConfigurableEnvironment',
]);
const CONFIGURATION = /(?:Config|Configuration|Settings|Props|Properties)$/u;

type Block = {
  readonly view: SourceView;
  readonly offset: number;
  readonly isEnum: (name: string) => boolean;
};

function getsConfiguration(block: Block, value: string): boolean {
  const [, receiver, method, keys] = GETTER.exec(value) ?? [];
  if (
    receiver === undefined ||
    !READERS.test(String(method)) ||
    !LITERALS.test(String(keys).trim())
  ) {
    return false;
  }
  const types = declaredTypes(block.view, receiver, block.offset);
  return (
    types.length > 0 &&
    types.every(({ type }) =>
      RESOLVERS.has(type)
        ? /^(?:getProperty|getRequiredProperty)$/u.test(String(method))
        : CONFIGURATION.test(type),
    )
  );
}

function readsSource(block: Block, value: string): boolean {
  const system = SYSTEM.exec(value)?.[1];
  return system === undefined ? getsConfiguration(block, value) : LITERALS.test(system.trim());
}

function convertedValue(block: Block, value: string): string {
  const layers = [value];
  for (const layer of layers) {
    const [, owner, conversion, inner] = CONVERSION.exec(layer) ?? [];
    if (
      owner !== undefined &&
      (BOXED.has(owner) || (conversion === 'valueOf' && block.isEnum(owner)))
    ) {
      layers.push(String(inner).trim());
    }
  }
  return lastOf(layers, value);
}

function readsConfiguration(block: Block, value: string): boolean {
  const core = convertedValue(block, value);
  if (new RegExp(`^${LITERAL}$`, 'u').test(core)) {
    return true;
  }
  return !CONVERSION.test(core) && readsSource(block, core);
}

function immutable(block: Block, field: string): boolean {
  const types = declaredTypes(block.view, `this.${field}`, block.offset);
  return types.length > 0 && types.every(({ type }) => BOXED.has(type) || block.isEnum(type));
}

/**
 * Whether the line is in an `if (field == null)` block that only fills an immutable field from configuration: two
 * threads that race compute the same value.
 */
export function fillsFromConfiguration(
  view: SourceView,
  line: number,
  isEnum: (name: string) => boolean,
): boolean {
  const at = view.starts[line - 1];
  const next = view.starts[line] ?? view.clean.length;
  if (at === undefined) {
    return false;
  }
  return [...view.clean.matchAll(LAZY)].some((match) => {
    const open = match.index + match[0].length - 1;
    const close = matchingClose(view.clean, open, '{}');
    if (match.index >= next || close < at) {
      return false;
    }
    const body = view.source.slice(open + 1, close).replaceAll(COMMENTS, '$1');
    const assignment = ASSIGNMENT.exec(body);
    const block = { view, offset: open, isEnum };
    return (
      assignment !== null &&
      assignment[1] === match[1] &&
      immutable(block, String(match[1])) &&
      readsConfiguration(block, String(assignment[2]).trim())
    );
  });
}
