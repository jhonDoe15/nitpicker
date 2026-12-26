import path from 'node:path';
import { statementRange } from '../log-forging/evidence/input-evidence.mts';
import { declarationHolding, type SourceView } from '../log-forging/evidence/method-headers.mts';
import { declaredTypes } from '../types/declared-types.mts';

const FOLD =
  /\.\s*(equalsIgnoreCase|compareToIgnoreCase|regionMatches|toLowerCase|toUpperCase)\s*\(\s*([^()]*(?:\([^()]*\))?)/gu;
const RECEIVER = /("(?:[^"\\]|\\.)*"|(?:[\w$]+(?:\(\))?\s*\.\s*)*[\w$]+(?:\(\))?)\s*$/u;
const FORMAT = new RegExp(
  '^"(?:(?:application|text|image|audio|video|multipart)/[\\w.+-]+|\\.\\w+|' +
    'csv|tsv|json|xml|ya?ml|pdf|html?|txt|text|png|jpe?g|gif|svg|zip|gzip|https?|ftp|asc|desc|true|false|' +
    'yes|no|on|off|utf-?8|ascii)"$',
  'iu',
);
const NAME_OF = /^(?:this\.)?([\w$]+)(\.[A-Z][A-Z0-9_]*)?\.name\(\)$/u;
const NEUTRAL_LOCALE = /^Locale\.(?:ROOT|ENGLISH|US)$/u;
const WORD = /[A-Z]?[a-z]+|[A-Z]+(?![a-z])/gu;
const DECIDING_STEMS = [
  'access account admin allow authenticat authori black block credential deny deni forbid grant key login',
  'origin owner pass path permi prefix principal privileg role root scope secret secur session signature',
  'super tenant token uri url user white host',
]
  .join(' ')
  .split(' ');
const DECIDING_WORDS = new Set(['ip']);

export type Folding = { readonly view: SourceView; readonly isEnum: (name: string) => boolean };
type Site = Folding & { readonly offset: number };

function namesDecision(text: string): boolean {
  return [...text.replaceAll(/\bLocale\.[A-Z]+/gu, '').matchAll(WORD)]
    .map(([word]) => word.toLowerCase())
    .some(
      (word) => DECIDING_WORDS.has(word) || DECIDING_STEMS.some((stem) => word.startsWith(stem)),
    );
}

function enumName({ view, isEnum, offset }: Site, value: string): boolean {
  const [, holder, constant] = NAME_OF.exec(value) ?? [];
  if (holder === undefined) {
    return false;
  }
  if (constant !== undefined) {
    return isEnum(holder);
  }
  const types = declaredTypes(view, holder, offset);
  return types.length > 0 && types.every(({ type }) => isEnum(type));
}

type Fold = { readonly method: string; readonly receiver: string; readonly argument: string };

function constantFold(site: Site, { method, receiver, argument }: Fold): boolean {
  if (method === 'equalsIgnoreCase' || method === 'compareToIgnoreCase') {
    return [receiver, argument].some((value) => FORMAT.test(value) || enumName(site, value));
  }
  return method.startsWith('to') && NEUTRAL_LOCALE.test(argument) && enumName(site, receiver);
}

function foldsOnlyConstants(site: Site, statement: string): boolean {
  const folds = [...statement.matchAll(FOLD)];
  return (
    folds.length > 0 &&
    folds.every((fold) => {
      const receiver = RECEIVER.exec(statement.slice(0, fold.index))?.[1] ?? '';
      const plain = receiver.replaceAll(/\s/gu, '');
      const argument = String(fold[2]).trim();
      return constantFold(site, { method: String(fold[1]), receiver: plain, argument });
    })
  );
}

/**
 * Whether every case folding of the statement at a line compares a format or protocol name, or an enum name, in a
 * method and class that name nothing an allow or deny decision is made on.
 */
export function foldsNoDecision(folding: Folding, file: string, line: number): boolean {
  const { view } = folding;
  if (view.starts[line - 1] === undefined) {
    return false;
  }
  const [start, end] = statementRange(view, line);
  const declaration = declarationHolding(view, start + view.clean.slice(start, end).search(/\S/u));
  if (declaration === undefined) {
    return false;
  }
  const header = view.source.slice(
    view.clean.lastIndexOf('}', declaration.open) + 1,
    declaration.bodyEnd,
  );
  const named = `${path.basename(file, '.java')} ${header}`;
  const site = { ...folding, offset: start };
  return !namesDecision(named) && foldsOnlyConstants(site, view.source.slice(start, end));
}
