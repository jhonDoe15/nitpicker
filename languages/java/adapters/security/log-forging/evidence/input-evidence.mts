import { fileInputs, namesIn, type FileInputs } from './input-flow.mts';
import { declarationOver, sourceView, type SourceView } from './method-headers.mts';

export type SourceFacts = { readonly view: SourceView; readonly inputs: FileInputs };

const CONTINUED_END = /(?:[(,+=?:]|&&|\|\||->)$/u;
const CONTINUED_START = /^(?:[.+)?:]|&&|\|\|)/u;
const STATEMENT_LINES = 12;
const LAMBDA_NAME = /^lambda\$(.+?)\$\d+$/u;

export function sourceFacts(source: string): SourceFacts {
  const view = sourceView(source);
  return { view, inputs: fileInputs(view) };
}

function startOf(view: SourceView, index: number): number {
  return view.starts[index] ?? view.clean.length;
}

function lineText(view: SourceView, index: number): string {
  return view.clean.slice(startOf(view, index), startOf(view, index + 1));
}

function continues(view: SourceView, index: number): boolean {
  return (
    CONTINUED_END.test(lineText(view, index).trimEnd()) ||
    CONTINUED_START.test(lineText(view, index + 1).trimStart())
  );
}

function depthOf(text: string): number {
  return (text.match(/\(/gu) ?? []).length - (text.match(/\)/gu) ?? []).length;
}

function firstLine(view: SourceView, index: number): number {
  const earlier = Array.from(
    { length: Math.min(index, STATEMENT_LINES) },
    (_, step) => index - 1 - step,
  );
  const stop = earlier.find((candidate) => !continues(view, candidate));
  return stop === undefined ? index - earlier.length : stop + 1;
}

function lastLine(view: SourceView, first: number, index: number): number {
  let depth = depthOf(view.clean.slice(view.starts[first], view.starts[index + 1]));
  const later = Array.from({ length: STATEMENT_LINES }, (_, step) => index + step);
  const ending = later.find((candidate) => {
    const open = depth > 0 || continues(view, candidate);
    depth += depthOf(lineText(view, candidate + 1));
    return (
      candidate + 1 >= view.starts.length ||
      lineText(view, candidate).trimEnd().endsWith(';') ||
      !open
    );
  });
  return ending ?? index + STATEMENT_LINES;
}

export function statementRange(view: SourceView, line: number): [number, number] {
  const first = firstLine(view, line - 1);
  const last = lastLine(view, first, line - 1);
  return [startOf(view, first), startOf(view, last + 1)];
}

/**
 * The method a SpotBugs method name stands for: a lambda body (`lambda$listen$0`) names the method that holds
 * it, and a constructor (`<init>`, `lambda$new$0`) is declared under its class name.
 */
export function sourceMethodName(name: string, className: string): string {
  const held = LAMBDA_NAME.exec(name)?.[1] ?? name;
  return held === '<init>' || held === 'new' ? className : held;
}

/**
 * Whether the statement at a line logs a value read from outside the program: a parameter bound from the request
 * or a message, a text parameter of a request handler or listener, a request, record or message object, a local
 * assigned from one of those, or a parameter that a method of the same file passes one of those to.
 */
export function logsInput({ view, inputs }: SourceFacts, method: string, line: number): boolean {
  if (view.starts[line - 1] === undefined) {
    return false;
  }
  const range = statementRange(view, line);
  const declaration = declarationOver(view, method, range);
  const names = declaration === undefined ? undefined : inputs.get(declaration);
  return names !== undefined && namesIn(view, range).some((name) => names.has(name));
}
