import path from 'node:path';
import { statementRange } from '../log-forging/evidence/input-evidence.mts';
import { declarationHolding, type SourceView } from '../log-forging/evidence/method-headers.mts';

const FOLD =
  /\.\s*(equalsIgnoreCase|compareToIgnoreCase|regionMatches|toLowerCase|toUpperCase)\s*\(\s*([^()]*(?:\([^()]*\))?)/gu;
const RECEIVER = /("(?:[^"\\]|\\.)*"|(?:[\w$]+(?:\(\))?\s*\.\s*)*[\w$]+(?:\(\))?)\s*$/u;
const CONSTANT = /^(?:"(?:[^"\\]|\\.)*"|(?:[\w$]+\.)*[A-Z][A-Z0-9_]+|[\w$.]+\.name\(\))$/u;
const NEUTRAL_LOCALE = /^Locale\.(?:ROOT|ENGLISH|US)$/u;
const WORD = /[A-Z]?[a-z]+|[A-Z]+(?![a-z])/gu;
const DECIDING = new Set(
  [
    'access account admin allow allowed auth authenticate authentication authorities authority authorization',
    'authorize block blocked credential credentials deny denied forbid forbidden grant granted host login',
    'origin owner password path permission permissions permit prefix principal privilege role roles scope',
    'secret secure security session tenant token uri url user username',
  ]
    .join(' ')
    .split(' '),
);

function namesDecision(text: string): boolean {
  return (text.match(WORD) ?? []).some((word) => DECIDING.has(word.toLowerCase()));
}

function constantFold(method: string, receiver: string, argument: string): boolean {
  if (method === 'equalsIgnoreCase' || method === 'compareToIgnoreCase') {
    return CONSTANT.test(receiver) || CONSTANT.test(argument);
  }
  const enumerated =
    receiver.endsWith('.name()') || receiver.match(WORD)?.includes('enum') === true;
  return method.startsWith('to') && NEUTRAL_LOCALE.test(argument) && enumerated;
}

function foldsOnlyConstants(statement: string): boolean {
  const folds = [...statement.matchAll(FOLD)];
  return (
    folds.length > 0 &&
    folds.every((fold) => {
      const receiver = RECEIVER.exec(statement.slice(0, fold.index))?.[1] ?? '';
      return constantFold(String(fold[1]), receiver.replaceAll(/\s/gu, ''), String(fold[2]).trim());
    })
  );
}

/**
 * Whether the case folding of the statement at a line compares only constants, enum names and the like, in a
 * method and class that name nothing an allow or deny decision is made on.
 */
export function foldsNoDecision(view: SourceView, file: string, line: number): boolean {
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
  return !namesDecision(named) && foldsOnlyConstants(view.source.slice(start, end));
}
