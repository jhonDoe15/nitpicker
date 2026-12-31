import { readFileSync } from 'node:fs';
import type { CheckstyleShare } from './checkstyle-share.mts';
import { seesLineEnds } from './project/added-modules.mts';
import { configKeys } from './project/config-modules.mts';

type SourceFiles = {
  readonly files: readonly string[];
  readonly sent: readonly string[];
  readonly left: readonly string[];
};
type FileBytes = {
  readonly file: string;
  readonly isMarked: boolean;
  readonly hasTabs: boolean;
  readonly hasReturns: boolean;
};

const BYTE_ORDER_MARK = [0xef, 0xbb, 0xbf];
const LINE_BREAK = /\r\n|\r|\n/u;

function bytesOf(file: string): FileBytes {
  const bytes = readFileSync(file);
  return {
    file,
    isMarked: BYTE_ORDER_MARK.every((byte, index) => bytes[index] === byte),
    hasTabs: bytes.includes('\t'),
    hasReturns: bytes.includes('\r'),
  };
}

function isFileNameFilteredByCheckstyle(file: string): boolean {
  return file.endsWith('module-info.java');
}

/**
 * The files of a list that Checkstyle checks: those the engine reads, and those left to Checkstyle because the engine
 * would find something else in them. Checkstyle parses no file with a byte order mark, so such a file is neither.
 */
export function sourceFiles(
  list: string,
  { engine, added = [] }: Pick<CheckstyleShare, 'engine' | 'added'>,
): SourceFiles {
  const files = list
    .split(LINE_BREAK)
    .filter((file) => file !== '' && !isFileNameFilteredByCheckstyle(file));
  const isCheckingTabs = configKeys(engine).has('FileTabCharacter');
  const isSeeingReturns = added.some(seesLineEnds);
  function isLeft({ isMarked, hasTabs, hasReturns }: FileBytes): boolean {
    return isMarked ? hasTabs && isCheckingTabs : hasReturns && isSeeingReturns;
  }
  const read = files.map(bytesOf);
  const sent = read.filter((bytes) => !(bytes.isMarked || isLeft(bytes)));
  return {
    files,
    sent: sent.map(({ file }) => file),
    left: read.filter(isLeft).map(({ file }) => file),
  };
}
