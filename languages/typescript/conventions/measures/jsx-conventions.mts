import type TypeScript from 'typescript';
import type {
  ChoiceDefinition,
  Chooser,
  ChosenOptions,
} from '../typed/prettier-convention-types.mts';
import { winner } from '../layout-measures.mts';
import { startEngineEvidence } from './engine/engine-evidence.mts';
import { descendants, parsedSource } from './typescript-syntax.mts';

const DOUBLE = 'double';
const SINGLE = 'single';
const NEW_LINE = 'newLine';
const SAME_LINE = 'sameLine';

const JSX_FILES = ['**/*.{tsx,jsx}'];

function mayHoldJsx(text: string): boolean {
  return text.includes('<');
}

function followedOr(measure: ChoiceDefinition['measure']): ChoiceDefinition['measure'] {
  return (text, file, evidence) => (evidence === undefined ? measure(text, file) : evidence[0]);
}

export const JSX_CONVENTIONS: readonly ChoiceDefinition[] = [
  {
    id: 'prettier.jsxQuotes',
    label: 'JSX attribute quotes',
    options: [DOUBLE, SINGLE],
    optionLabels: { double: 'double ("")', single: "single ('')" },
    fallback: DOUBLE,
    files: JSX_FILES,
    scope: 'layout',
    evidence: { name: 'jsx-quotes', read: startEngineEvidence, mayHold: mayHoldJsx },
    measure: followedOr(jsxQuotes),
  },
  {
    id: 'prettier.bracketSameLine',
    label: 'JSX closing bracket',
    options: [NEW_LINE, SAME_LINE],
    optionLabels: { newLine: 'on its own line', sameLine: 'after the last attribute' },
    fallback: NEW_LINE,
    files: JSX_FILES,
    scope: 'layout',
    evidence: { name: 'jsx-brackets', read: startEngineEvidence, mayHold: mayHoldJsx },
    measure: followedOr(bracketPlacement),
  },
];

export function jsxConventionOptions(chosen: Chooser): ChosenOptions {
  return {
    ...chosen('prettier.jsxQuotes', (value) => ({ jsxSingleQuote: value === SINGLE })),
    ...chosen('prettier.bracketSameLine', (value) => ({ bracketSameLine: value === SAME_LINE })),
  };
}

type JsxNodes = {
  readonly ts: typeof TypeScript;
  readonly source: TypeScript.SourceFile;
  readonly nodes: readonly TypeScript.Node[];
};

function jsxNodes(text: string, file: string): JsxNodes | undefined {
  if (!mayHoldJsx(text)) {
    return undefined;
  }
  const { ts, source } = parsedSource(text, file);
  return { ts, source, nodes: descendants(ts, source) };
}

function jsxQuotes(text: string, file: string): string | undefined {
  const parsed = jsxNodes(text, file);
  if (parsed === undefined) {
    return undefined;
  }
  const { ts, nodes } = parsed;
  const quotes = nodes
    .flatMap((node) =>
      ts.isJsxAttribute(node) &&
      node.initializer !== undefined &&
      ts.isStringLiteral(node.initializer)
        ? [node.initializer.getText()]
        : [],
    )
    .filter((literal) => !literal.slice(1, -1).match(/["']/))
    .map((literal) => (literal.startsWith('"') ? DOUBLE : SINGLE));
  return winner({
    double: quotes.filter((quote) => quote === DOUBLE).length,
    single: quotes.filter((quote) => quote === SINGLE).length,
  });
}

function lineOf(source: TypeScript.SourceFile, position: number): number {
  return source.getLineAndCharacterOfPosition(position).line;
}

function bracketPlacement(text: string, file: string): string | undefined {
  const parsed = jsxNodes(text, file);
  if (parsed === undefined) {
    return undefined;
  }
  const { ts, source, nodes } = parsed;
  const counts = { newLine: 0, sameLine: 0 };
  for (const node of nodes) {
    const attributes = ts.isJsxOpeningElement(node) ? node.attributes.properties : [];
    const closeLine = lineOf(source, node.end - 1);
    const last = attributes.at(-1);
    if (last !== undefined && lineOf(source, node.getStart()) !== closeLine) {
      counts[closeLine > lineOf(source, last.end) ? NEW_LINE : SAME_LINE] += 1;
    }
  }
  return winner(counts);
}
