import type {
  Declaration,
  Parameter,
  SourceView,
} from '../log-forging/evidence/method-headers.mts';
import { declarationHolding } from '../log-forging/evidence/method-headers.mts';

export type Declared = { readonly type: string; readonly initializer: string | undefined };

const TYPE = String.raw`(?<![\w$.])((?:[\w$]+\.)*(?:[A-Z][\w$]*|int|long|short|byte|boolean|float|double|char|var))`;
const GENERICS = String.raw`(?:\s*<[^;=(){}]*>)?`;
const ARRAY = String.raw`((?:\s*\[\s*\]|\s*\.\.\.)*)`;
const NOT_TYPES = new Set(['return', 'new', 'throw', 'case', 'else']);

function escaped(name: string): string {
  return name.replaceAll('$', String.raw`\$`);
}

function declarationsOf(text: string, name: string): Declared[] {
  const pattern = new RegExp(
    String.raw`${TYPE}${GENERICS}${ARRAY}\s+${escaped(name)}(?![\w$])(?=\s*([=;:),]))`,
    'gu',
  );
  return [...text.matchAll(pattern)]
    .filter((match) => !NOT_TYPES.has(String(match[1])))
    .map((match) => {
      const after = text.slice(match.index + match[0].length).trimStart();
      return {
        type: `${String(match[1]).split('.').at(-1) ?? ''}${(match[2] ?? '') === '' ? '' : '[]'}`,
        initializer: after.startsWith('=') ? after.slice(1, after.indexOf(';')).trim() : undefined,
      };
    });
}

function parameterType(parameter: Parameter): Declared {
  const array = /\[|\.\.\./u.test(parameter.text) ? '[]' : '';
  return { type: `${parameter.type}${array}`, initializer: undefined };
}

function boundUntyped(body: string, name: string): boolean {
  const word = escaped(name);
  const lambda = String.raw`(?<![\w$.])${word}\s*->|\([^()]*(?<![\w$.])${word}\s*(?:,[^()]*)?\)\s*->`;
  const further = String.raw`\b[A-Z]\w*\s+[\w$]+\s*(?:=[^;()]*)?,\s*${word}\s*[=;,]`;
  return new RegExp(`${lambda}|${further}`, 'u').test(body);
}

function localTypes(
  view: SourceView,
  declaration: Declaration,
  name: string,
  offset: number,
): Declared[] {
  const parameters = declaration.parameters.filter((parameter) => parameter.name === name);
  const body = view.clean.slice(declaration.bodyStart, offset);
  return [...parameters.map(parameterType), ...declarationsOf(body, name)];
}

function fieldTypes(view: SourceView, name: string): Declared[] {
  const outside = view.declarations.reduce(
    (text, { bodyStart, bodyEnd }) =>
      `${text.slice(0, bodyStart)}${' '.repeat(Math.max(0, bodyEnd - bodyStart))}${text.slice(bodyStart + Math.max(0, bodyEnd - bodyStart))}`,
    view.clean,
  );
  return declarationsOf(outside, name).filter(({ type }) => type !== '');
}

/**
 * The types a name is declared with where it is read: the method's parameters and earlier locals, or
 * the file's fields. No type is given for a name a lambda or a second declarator binds.
 */
export function declaredTypes(view: SourceView, name: string, offset: number): Declared[] {
  const own = name.startsWith('this.');
  const plain = own ? name.slice('this.'.length) : name;
  const declaration = declarationHolding(view, offset);
  if (own || declaration === undefined) {
    return fieldTypes(view, plain);
  }
  const local = localTypes(view, declaration, plain, offset);
  if (local.length > 0) {
    return local;
  }
  const body = view.clean.slice(declaration.bodyStart, declaration.bodyEnd);
  return boundUntyped(body, plain) ? [] : fieldTypes(view, plain);
}
