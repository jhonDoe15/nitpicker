import type { Source } from '../source/java-source.mts';
import { escapeRegExp } from '../../../../../shared/paths/glob.mts';
import { enclosingOpen } from '../../../adapters/kotlin/scan/kotlin-source.mts';
import { matchingOpenParen } from '../kotlin/shared/kotlin-scan.mts';
import { resolves, type Found } from './http-calls.mts';

const URL_TYPE = { simple: 'URL', fqn: 'java.net.URL' };
const MILLISECONDS = '10_000';
const DECLARATION = new RegExp(
  [
    /^([ \t]*)HttpURLConnection\s+([A-Za-z_]\w*)\s*=\s*/,
    /\(\s*HttpURLConnection\s*\)\s*([A-Za-z_]\w*)/,
    /\s*\.\s*openConnection\s*\(\s*\)\s*;/,
  ]
    .map(({ source }) => source)
    .join(''),
  'gmu',
);

const TYPE_HEADER = /(?<![\w.])(?:class|interface|enum|record)\s+\w[^;{}]*$/u;
const CREATED_TYPE = /\bnew\s+[\w.]+\s*(?:<[^(){};]*>\s*)?$/u;

type Use = {
  readonly code: string;
  readonly name: string;
  readonly from: number;
  readonly to: number;
};

function usedOnlyThroughCalls({ code, name, from, to }: Use): boolean {
  const uses = [
    ...code
      .slice(from, to)
      .matchAll(new RegExp(String.raw`(?<![\w.$])${escapeRegExp(name)}\b`, 'gu')),
  ];
  return uses.every(({ index }) => /^\s*\./u.test(code.slice(from + index + name.length, to)));
}

function isField(code: string, offset: number): boolean {
  const header = code.slice(0, enclosingOpen(code, offset)).trimEnd();
  if (TYPE_HEADER.test(header)) {
    return true;
  }
  return (
    header.endsWith(')') &&
    CREATED_TYPE.test(header.slice(0, matchingOpenParen(header, header.length - 1)))
  );
}

export function connectionFixes(source: Source): Found[] {
  const connection = { simple: 'HttpURLConnection', fqn: 'java.net.HttpURLConnection' };
  if (!(resolves(source, connection) && resolves(source, URL_TYPE))) {
    return [];
  }
  return [...source.code.matchAll(DECLARATION)].flatMap((found) => {
    const [whole = '', indent = '', name = '', receiver = ''] = found;
    const method = source.methods.find(
      ({ open, close }) => open < found.index && found.index < close,
    );
    const end = found.index + whole.length;
    const typed = new RegExp(String.raw`\bURL\s+${escapeRegExp(receiver)}\b`, 'u').test(
      source.code,
    );
    const settled =
      method !== undefined &&
      typed &&
      !isField(source.code, found.index) &&
      !source.code.slice(method.open, method.close).includes('setReadTimeout') &&
      usedOnlyThroughCalls({ code: source.code, name, from: end, to: method.close });
    return settled
      ? [
          {
            at: found.index,
            edits: [
              {
                start: end,
                end,
                text: `\n${indent}${name}.setConnectTimeout(${MILLISECONDS});\n${indent}${name}.setReadTimeout(${MILLISECONDS});`,
              },
            ],
          },
        ]
      : [];
  });
}
