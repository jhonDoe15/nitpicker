import type { RecipeFix } from '../../../../../core/fix/typed/fix-types.mts';
import { escapeRegExp } from '../../../adapters/typed/regex-escape.mts';
import { maskedOf } from '../source/java-text.mts';
import type { Planned, TestClassFile } from './gradle-task.mts';

type Text = { readonly path: string; readonly text: string };
type Renaming = {
  readonly file: TestClassFile;
  readonly texts: readonly Text[];
  readonly failsafeBuilt: boolean;
};

const RULE = { tool: 'test-runtime', rule: 'test-not-run' };
export const FAILSAFE_NAME = /^IT|IT$|ITCase$/u;
export const COLLECTED_NAME = /(?:Test|Tests|TestCase)$|^Test/u;

function collectedName(simple: string): string | undefined {
  const base = simple.replace(/^IT(?=[A-Z])/u, '').replace(/(?:ITCase|IT)$/u, '');
  const renamed = `${base}IntegrationTest`;
  return base === '' ||
    base === simple ||
    !COLLECTED_NAME.test(renamed) ||
    FAILSAFE_NAME.test(renamed)
    ? undefined
    : renamed;
}

function directoryOf(name: string): string {
  return name.slice(0, name.lastIndexOf('/') + 1);
}

export function simpleName(name: string): string {
  return name.slice(name.lastIndexOf('/') + 1).replace(/\.java$/u, '');
}

function mentioning(texts: readonly Text[], own: string, simple: string): string | undefined {
  const word = new RegExp(String.raw`\b${escapeRegExp(simple)}\b`, 'u');
  return texts.find(({ path, text }) => path !== own && word.test(text))?.path;
}

function obstacle(file: TestClassFile, texts: readonly Text[], renamed: string) {
  const simple = simpleName(file.path);
  const target = `${directoryOf(file.path)}${renamed}.java`;
  if (texts.some(({ path }) => path === target)) {
    return `${target} exists`;
  }
  const word = new RegExp(String.raw`\b${escapeRegExp(simple)}\b`, 'gu');
  const { code, literals } = maskedOf(file.text);
  if ([...literals.matchAll(word)].length !== [...code.matchAll(word)].length) {
    return `${simple} appears in a string of the class`;
  }
  const other = mentioning(texts, file.path, simple);
  return other === undefined ? undefined : `${other} mentions ${simple}`;
}

export function mavenRename({ file, texts, failsafeBuilt }: Renaming): Planned {
  if (failsafeBuilt) {
    return { declined: 'a pom of the project configures Failsafe or Surefire' };
  }
  const simple = simpleName(file.path);
  const renamed = collectedName(simple);
  if (renamed === undefined) {
    return { declined: `${simple} has no name that Surefire collects` };
  }
  const problem = obstacle(file, texts, renamed);
  if (problem !== undefined) {
    return { declined: problem };
  }
  const word = new RegExp(String.raw`\b${escapeRegExp(simple)}\b`, 'gu');
  const fix: RecipeFix = {
    finding: { ...RULE, path: file.path, line: 1 },
    edits: [
      {
        type: 'write',
        path: `${directoryOf(file.path)}${renamed}.java`,
        text: file.text.replace(word, () => renamed),
      },
      { type: 'delete', path: file.path },
    ],
  };
  return { fix };
}
