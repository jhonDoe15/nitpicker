import type { SourceView } from '../log-forging/evidence/method-headers.mts';

export type Declared = { readonly type: string; readonly initializer: string | undefined };
type Binding = Declared & { readonly at: number };

const TYPE = String.raw`(?<![\w$.])((?:[\w$]+\.)*(?:[A-Z][\w$]*|int|long|short|byte|boolean|float|double|char|var))`;
const GENERICS = String.raw`(?:\s*<[^;=(){}]*>)?`;
const ARRAY = String.raw`((?:\s*\[\s*\]|\s*\.\.\.)*)`;
const C_ARRAY = /^\s*\[/u;
const NOT_TYPES = new Set(['return', 'new', 'throw', 'case', 'else', 'yield']);

function escaped(name: string): string {
  return name.replaceAll('$', String.raw`\$`);
}

function bindingsOf(text: string, name: string): Binding[] {
  const pattern = new RegExp(
    String.raw`${TYPE}${GENERICS}${ARRAY}\s+${escaped(name)}(?![\w$])(?!\s*\()`,
    'gu',
  );
  return [...text.matchAll(pattern)]
    .filter((match) => !NOT_TYPES.has(String(match[1])))
    .map((match) => {
      const after = text.slice(match.index + match[0].length).trimStart();
      const array = (match[2] ?? '') !== '' || C_ARRAY.test(after);
      return {
        at: match.index,
        type: `${String(match[1]).split('.').at(-1) ?? ''}${array ? '[]' : ''}`,
        initializer: after.startsWith('=') ? after.slice(1, after.indexOf(';')).trim() : undefined,
      };
    });
}

function boundUntyped(text: string, name: string): boolean {
  const word = escaped(name);
  const lambda = String.raw`(?<![\w$.])${word}\s*->|\([^()]*(?<![\w$.])${word}\s*(?:,[^()]*)?\)\s*->`;
  const further = String.raw`\b[A-Z]\w*\s+[\w$]+\s*(?:=[^;()]*)?,\s*${word}\s*[=;,]`;
  return new RegExp(`${lambda}|${further}`, 'u').test(text);
}

/** The braces and the parentheses that are open at an offset. */
function openAt(text: string, offset: number): { braces: number[]; parentheses: number } {
  const braces: number[] = [];
  let parentheses = 0;
  for (const match of text.slice(0, offset).matchAll(/[(){}]/gu)) {
    if (match[0] === '{') {
      braces.push(match.index);
    } else if (match[0] === '}') {
      braces.pop();
    } else {
      parentheses += match[0] === '(' ? 1 : -1;
    }
  }
  return { braces, parentheses };
}

const PATTERN_HEAD = /\b(?:instanceof|case)\s+(?:final\s+)?$/u;

function inMethod(view: SourceView, at: number): boolean {
  return view.declarations.some(({ bodyStart, bodyEnd }) => bodyStart <= at && at <= bodyEnd);
}

/** Whether the braces around a declaration are still open where the name is read. */
function inScope(view: SourceView, at: number, offset: number): boolean {
  const declared = openAt(view.clean, at);
  const read = openAt(view.clean, offset).braces;
  return (
    declared.parentheses === 0 &&
    declared.braces.every((brace, depth) => read[depth] === brace) &&
    (at < offset || !inMethod(view, at))
  );
}

/** A pattern, loop, resource or catch variable of the method, whose scope the braces do not show. */
function boundInMethod(view: SourceView, at: number, offset: number): boolean {
  const inside = view.declarations.some(
    ({ bodyStart, bodyEnd }) => bodyStart <= at && at < offset && offset <= bodyEnd,
  );
  const pattern = PATTERN_HEAD.test(view.clean.slice(0, at));
  return inside && (pattern || openAt(view.clean, at).parentheses > 0);
}

function parametersOf(view: SourceView, name: string, offset: number): Declared[] {
  return view.declarations
    .filter(({ bodyStart, bodyEnd }) => bodyStart <= offset && offset <= bodyEnd)
    .flatMap(({ parameters }) => parameters.filter((parameter) => parameter.name === name))
    .map((parameter) => {
      const array = /\[|\.\.\./u.test(parameter.text) ? '[]' : '';
      return { type: `${parameter.type}${array}`, initializer: undefined };
    });
}

/**
 * The types of the declarations a name may stand for where it is read: the parameters of the method, the locals
 * of the enclosing blocks, its pattern and loop variables and the fields of the enclosing classes. No type is
 * given for an inherited name, or one a lambda or a second declarator binds.
 */
export function declaredTypes(view: SourceView, name: string, offset: number): Declared[] {
  const own = name.startsWith('this.');
  const plain = own ? name.slice('this.'.length) : name;
  if (!own && boundUntyped(view.clean, plain)) {
    return [];
  }
  const found = bindingsOf(view.clean, plain).filter(({ at }) =>
    own
      ? !inMethod(view, at) && inScope(view, at, offset)
      : inScope(view, at, offset) || boundInMethod(view, at, offset),
  );
  return own ? found : [...parametersOf(view, plain, offset), ...found];
}
