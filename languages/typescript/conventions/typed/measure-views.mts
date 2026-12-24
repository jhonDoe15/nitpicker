import { codeLines as untypedCodeLines, winner as untypedWinner } from '../layout-measures.mts';

export const codeLines: (text: string) => string[] = untypedCodeLines;

export const winner: (counts: Readonly<Record<string, number>>) => string | undefined =
  untypedWinner;
