import type { Span } from '../../../../adapters/near-duplicates/extract-types.mts';
import { lineAt as untypedLineAt } from '../../../../../../shared/conventions/lines.mts';
import { escapeRegExp as untypedEscapeRegExp } from '../../../../../../shared/paths/glob.mts';
import {
  afterGroup as untypedAfterGroup,
  braceDepths as untypedBraceDepths,
  closingIndex as untypedClosingIndex,
  enclosingOpen as untypedEnclosingOpen,
  literalAt as untypedLiteralAt,
  openBrackets as untypedOpenBrackets,
  scanKotlinSource as untypedScanKotlinSource,
  splitArguments as untypedSplitArguments,
} from '../../../../adapters/kotlin/scan/kotlin-source.mts';

export const escapeRegExp: (value: string) => string = untypedEscapeRegExp;
export type { Span };
import type { Literal, Scanned } from '../../../../adapters/kotlin/scan/typed/scan-shapes.mts';

export type KotlinEdit = Span & { readonly text: string };

export type KotlinLiteral = Literal;

export type ScannedKotlin = Scanned;

export type KotlinFound = {
  readonly rule?: string;
  readonly offset: number;
  readonly alsoOffsets?: readonly number[];
  readonly edits: readonly KotlinEdit[];
};

export type KotlinMarker = {
  readonly rule: string;
  readonly offset: number;
  readonly subject: string;
  readonly end: number;
};

export type KotlinCodeMarker = KotlinMarker & { readonly confident: boolean };

export const lineAt: (text: string, index: number) => number = untypedLineAt;

export const braceDepths: (code: string) => Int32Array = untypedBraceDepths;

export const closingIndex: (code: string, open: number) => number = untypedClosingIndex;
export const afterGroup: (code: string, at: number, opening: RegExp) => number = untypedAfterGroup;

export const enclosingOpen: (code: string, offset: number, opener?: string) => number =
  untypedEnclosingOpen;

export const openBrackets: (code: string, offset: number, opener?: string) => number[] =
  untypedOpenBrackets;

export const literalAt: (scanned: ScannedKotlin, offset: number) => KotlinLiteral | undefined =
  untypedLiteralAt;

export const scanKotlinSource: (source: string) => ScannedKotlin = untypedScanKotlinSource;

export const splitArguments: (
  code: string,
  open: number,
) => { readonly close: number; readonly parts: readonly Span[] } = untypedSplitArguments;

const PAREN_STEP: Readonly<Record<string, number>> = { ')': 1, '(': -1 };

export function matchingOpenParen(code: string, close: number): number {
  let depth = 0;
  for (const [offset, character] of code
    .slice(0, close + 1)
    .split('')
    .reverse()
    .entries()) {
    depth += PAREN_STEP[character] ?? 0;
    if (depth === 0) {
      return close - offset;
    }
  }
  return -1;
}
