import { readFileSync } from 'node:fs';
import path from 'node:path';
import { describe, expect, it } from 'vitest';
import type { ExceptionEntry } from '../../exceptions/finding-exceptions.mts';
import { evaluateFileLimits } from '../../rules/file-limits.mts';
import { declarationLine, hash, nameFreeHash } from '../../rules/finding-parts.mts';
import { classLimitFindings } from '../../rules/size/class-limits.mts';
import { folderDepthFindings } from '../../rules/size/folder-depth.mts';
import { evaluateStructure } from '../../rules/structure.mts';

type Case = { readonly name: string; readonly findings: readonly unknown[] };
type Accepting = { readonly exceptions?: readonly ExceptionEntry[] };
type File = { readonly path: string; readonly kind: string; readonly text: string };
type MeasuredFunction = {
  readonly name: string;
  readonly start: number;
  readonly end: number;
  readonly lines: number;
  readonly statements: number;
  readonly maxControlNesting: number;
  readonly parameters: number;
  readonly override?: true;
};
type Cases = {
  readonly functions: readonly (Case & {
    readonly path: string;
    readonly text: string;
    readonly functions: readonly MeasuredFunction[];
    readonly hints?: { readonly lines?: string };
  })[];
  readonly files: readonly (Case &
    Accepting & { readonly files: readonly File[]; readonly thresholds?: object })[];
  readonly classes: readonly (Case &
    Accepting & { readonly classes: readonly object[]; readonly thresholds?: object })[];
  readonly folders: readonly (Case &
    Accepting & {
      readonly limit: number;
      readonly wording: {
        readonly subject: string;
        readonly below: string;
        readonly advice: string;
      };
      readonly files: readonly { readonly path: string; readonly kind: string }[];
    })[];
};

const COUNTED_FROM = 'src/';
const CASES: Cases = JSON.parse(readFileSync(new URL('limit-cases.json', import.meta.url), 'utf8'));
const analyzerName = 'structure';

function plain(findings: readonly unknown[]): unknown {
  return JSON.parse(JSON.stringify(findings));
}

function depthOf(file: { readonly path: string }): number | undefined {
  const folder = path.posix.dirname(file.path);
  return folder.startsWith(COUNTED_FROM) ? folder.split('/').length - 1 : undefined;
}

describe('the rows of the limits that the engine writes too', () => {
  it.each(CASES.functions)(
    'of functions: $name',
    ({ path: file, text, functions, hints, findings }) => {
      const lines = text.split(/\r?\n/u);
      const entries = functions.map((entry) => {
        const code = lines.slice(entry.start - 1, entry.end).join('\n');
        return {
          file,
          ...entry,
          numberedAmongSameSource: true,
          sourceHash: hash(code),
          anchorHash: nameFreeHash(code, entry.name),
          declarationHash: hash(declarationLine(code)),
        };
      });

      expect(
        plain(evaluateStructure({ functions: entries }, analyzerName, { hints: { ...hints } })),
      ).toEqual(findings);
    },
  );

  it.each(CASES.files)(
    'of files: $name',
    ({ files, thresholds = {}, exceptions = [], findings }) => {
      expect(plain(evaluateFileLimits(files, { analyzerName, thresholds, exceptions }))).toEqual(
        findings,
      );
    },
  );

  it.each(CASES.classes)(
    'of classes: $name',
    ({ classes, thresholds = {}, exceptions = [], findings }) => {
      expect(plain(classLimitFindings(classes, { analyzerName, thresholds, exceptions }))).toEqual(
        findings,
      );
    },
  );

  it.each(CASES.folders)(
    'of folders: $name',
    ({ files, limit, wording, exceptions = [], findings }) => {
      const options = { analyzerName, limit, depthOf, exceptions };
      const said = { ...wording, advice: () => wording.advice };

      expect(plain(folderDepthFindings(files, { ...options, wording: said }))).toEqual(findings);
    },
  );
});
