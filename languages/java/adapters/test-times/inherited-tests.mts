import { readFileSync } from 'node:fs';
import { escapeRegExp } from '../../../../shared/paths/glob.mts';
import {
  qualifiedName as qualifiedNameUntyped,
  sourceOfType as sourceOfTypeUntyped,
} from './integration-tests.mts';
import type { Locate } from './typed/locate-type.mts';
import { testMethod } from './test-methods.mts';

type SourceFile = { readonly relative: string; readonly file: string };
export type InheritedMethod = {
  readonly source: string;
  readonly className: string;
  readonly method: { readonly line: number; readonly text: string };
};

const qualifiedName: (text: string, name: string) => string = qualifiedNameUntyped;
const sourceOfType: (
  locate: Locate,
  projectRoot: string,
  qualified: string,
) => SourceFile | undefined = sourceOfTypeUntyped;

const MAX_LEVELS = 10;

export function superclassOf(text: string, className: string): string | undefined {
  const simple = String(className.split(/[.$]/u).at(-1));
  const declaration = new RegExp(
    String.raw`\bclass\s+${escapeRegExp(simple)}\b(?:<[^{]*?>)?[^{]*?(?:\bextends\s+([\w.]+)|:\s*([\w.]+)\s*\()`,
    'u',
  ).exec(text);
  return declaration?.[1] ?? declaration?.[2];
}

type Ancestor = { readonly text: string; readonly className: string };

function parentOf(
  { text, className }: Ancestor,
  locate: Locate,
  projectRoot: string,
): (Ancestor & { readonly source: string }) | undefined {
  const written = superclassOf(text, className);
  if (written === undefined) {
    return undefined;
  }
  const qualified = qualifiedName(text, written);
  const found = sourceOfType(locate, projectRoot, qualified);
  return found === undefined
    ? undefined
    : { source: found.relative, className: qualified, text: readFileSync(found.file, 'utf8') };
}

export function inheritedMethod({
  text,
  testCase,
  locate,
  projectRoot,
}: {
  text: string;
  testCase: { readonly className: string; readonly name: string };
  locate: Locate;
  projectRoot: string;
}): InheritedMethod | undefined {
  const pending: Ancestor[] = [{ text, className: testCase.className }];
  for (const current of pending) {
    const parent = parentOf(current, locate, projectRoot);
    if (parent === undefined) {
      continue;
    }
    const method = testMethod(parent.text, testCase.name, parent.className);
    if (method !== undefined) {
      return { source: parent.source, className: parent.className, method };
    }
    if (pending.length < MAX_LEVELS) {
      pending.push(parent);
    }
  }
  return undefined;
}
