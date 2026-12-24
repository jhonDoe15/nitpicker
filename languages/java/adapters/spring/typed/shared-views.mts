import {
  appendAll as untypedAppendAll,
  largest as untypedLargest,
} from '../../../../../shared/lists/items.mjs';
import {
  projectFilePaths as untypedProjectFilePaths,
  projectFilesUnder as untypedProjectFilesUnder,
} from '../../../../../shared/project-files/project-files.mts';
import { editDistance as untypedEditDistance } from '../../../../../shared/messages/closest-match.mts';
import { escapeRegExp as untypedEscapeRegExp } from '../../../../../shared/paths/glob.mts';
import { prefixesOf as untypedPrefixesOf } from '../../../../../shared/paths/prefixes.mts';

export const escapeRegExp: (text: string) => string = untypedEscapeRegExp;
export const largest: (values: readonly number[]) => number = untypedLargest;
export const projectFilesUnder: (root: string) => string[] = untypedProjectFilesUnder;
export const projectFilePaths: (root: string) => string[] = untypedProjectFilePaths;

export const editDistance: (left: string, right: string) => number = untypedEditDistance;
export const prefixesOf: (text: string, separator: string) => string[] = untypedPrefixesOf;
export const appendAll: <T>(target: T[], items: readonly T[]) => T[] = untypedAppendAll;
