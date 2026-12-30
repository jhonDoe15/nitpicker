import { createRequire } from 'node:module';
import {
  requiredLiterals,
  rootedPath,
} from '../../../../../../shared/paths/path-glob/path-glob.mts';
import { memoized, once } from '../../../../../../shared/values/caching/memoized.mts';
import { fieldOf } from '../../../../../../shared/values/readers.mts';

type Answers = string;
export type GlobPath = {
  readonly text: string;
  readonly folders: Answers;
  readonly names: Answers;
  readonly others: Answers;
};
export type GlobTest = (path: GlobPath) => boolean;
export type GlobTests = { readonly hit: GlobTest; readonly flipped: GlobTest };
type TextTest = (text: string, rooted: string) => boolean;

type Minimatch = { match: (path: string) => boolean };
type MinimatchClass = new (pattern: string, options: object) => Minimatch;

const MINIMATCH_OPTIONS = { dot: true };
const PLAIN_BRACES = /\{[^{}/]*\}/gu;
const TANGLED = /[!#()[\]\\|{}]|(?:^|\/)\.{1,2}(?:\/|$)/u;
const DOT_CHOICE = /[{,]\.*[,}]/u;
const PLAIN_TEXT = /^[\w@./-]*$/u;
const ANY_FILE = 'file';
const ANY_NAME = '*';
const ANY_DEPTH = '**';
const YES = '1';
const NO = '0';
const FLIPPED_OPTIONS = { ...MINIMATCH_OPTIONS, flipNegate: true };

const eslintRequire = createRequire(createRequire(import.meta.url).resolve('eslint'));
const configArrayRequire = createRequire(eslintRequire.resolve('@eslint/config-array'));
const minimatchClass: unknown = fieldOf(configArrayRequire('minimatch'), 'Minimatch');

function isMinimatchClass(value: unknown): value is MinimatchClass {
  return typeof value === 'function';
}

function minimatchOf(pattern: string, options: object): Minimatch {
  if (!isMinimatchClass(minimatchClass)) {
    throw new TypeError('minimatch is not available');
  }
  return new minimatchClass(pattern, options);
}

function textTest(pattern: string, options: object = MINIMATCH_OPTIONS): TextTest {
  const matcher = minimatchOf(pattern, options);
  const literals = pattern.startsWith('!') ? [] : requiredLiterals(pattern);
  return (text, rooted) =>
    literals.every((literal) => rooted.includes(literal)) && matcher.match(text);
}

function partTest(pattern: string): TextTest {
  return PLAIN_TEXT.test(pattern) ? (text) => text === pattern : textTest(pattern);
}

function isSplittable(pattern: string): boolean {
  return !(TANGLED.test(pattern.replaceAll(PLAIN_BRACES, '')) || DOT_CHOICE.test(pattern));
}

function splitPath(text: string) {
  const start = text.lastIndexOf('/') + 1;
  return { folder: text.slice(0, start), name: text.slice(start) };
}

type Questions = {
  readonly indexOf: (question: string, test: () => TextTest) => number;
  readonly answers: (text: string) => Answers;
};

function questions(): Questions {
  const asked = new Map<string, { readonly index: number; readonly test: TextTest }>();
  return {
    indexOf(question, test) {
      const known = asked.get(question) ?? { index: asked.size, test: test() };
      asked.set(question, known);
      return known.index;
    },
    answers(text) {
      const rooted = rootedPath(text);
      const answers = Array.from(asked.values(), ({ test }) => test(text, rooted));
      return answers.map((answer) => (answer ? YES : NO)).join('');
    },
  };
}

type Asked = Readonly<Record<'folders' | 'names' | 'others', Questions>>;

function wholeTest({ others }: Asked, pattern: string, options: object): GlobTest {
  const question = `${options === FLIPPED_OPTIONS ? 'flipped ' : ''}${pattern}`;
  const index = others.indexOf(question, () => textTest(pattern, options));
  return (path) => path.others[index] === YES;
}

function splitTest(asked: Asked, pattern: string): GlobTest {
  const { folder, name } = splitPath(pattern);
  const isDeep = name === ANY_DEPTH;
  const fileGlob = `${folder}${PLAIN_TEXT.test(folder) ? ANY_FILE : ANY_NAME}`;
  const folderGlob = isDeep ? pattern : fileGlob;
  const nameGlob = isDeep ? ANY_NAME : name;
  const inFolder = asked.folders.indexOf(folderGlob, () => partTest(folderGlob));
  const named = asked.names.indexOf(nameGlob, () => partTest(nameGlob));
  const wholeText = once(() => textTest(pattern));
  return ({ text, folders, names }) =>
    text.endsWith('/')
      ? wholeText()(text, rootedPath(text))
      : folders[inFolder] === YES && names[named] === YES;
}

function testsOf(asked: Asked, pattern: string): GlobTests {
  const positive = pattern.replace(/^!/u, '');
  if (!isSplittable(positive)) {
    return {
      hit: wholeTest(asked, pattern, MINIMATCH_OPTIONS),
      flipped: wholeTest(asked, pattern, FLIPPED_OPTIONS),
    };
  }
  const flipped = splitTest(asked, positive);
  return { hit: positive === pattern ? flipped : (path) => !flipped(path), flipped };
}

export type GlobSet = {
  readonly tests: (pattern: string) => GlobTests;
  readonly path: (text: string) => GlobPath;
};

/**
 * Tests of many globs on many paths. A glob is asked about the folder and about the name of a path on their own, so
 * files of one folder share the first answer, and paths with equal `classOf` get the same answer from every glob.
 */
export function globSet(): GlobSet {
  const asked = { folders: questions(), names: questions(), others: questions() };
  const folderAnswers = memoized((folder: string) => asked.folders.answers(`${folder}${ANY_FILE}`));
  return {
    tests: (pattern) => testsOf(asked, pattern),
    path(text) {
      const { folder, name } = splitPath(text);
      return {
        text,
        folders: name === '' ? '' : folderAnswers(folder),
        names: name === '' ? '' : asked.names.answers(name),
        others: asked.others.answers(text),
      };
    },
  };
}

export function classOf({ folders, names, others }: GlobPath): string {
  return `${folders} ${names} ${others}`;
}
