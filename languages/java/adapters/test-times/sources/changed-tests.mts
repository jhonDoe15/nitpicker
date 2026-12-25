import { existsSync, readdirSync } from 'node:fs';
import path from 'node:path';
import { resolveInside } from '../../../../../shared/conventions/read-inside.mts';
import { readOptional } from '../../../../../shared/filesystem.mts';
import { type InheritedMethod, superclassOf } from '../inherited-tests.mts';
import { classBlock, outerClassName, templateMethods, testMethod } from '../test-methods.mts';
import { inModule } from '../../../builds/paths/module-path.mts';
import type { Method, SlowTest } from '../typed/slow-test-views.mts';
import type { LocateClass } from './test-class-sources.mts';

export type Baseline = { readonly root: string; readonly locateClass: LocateClass };
type Compared = {
  readonly name: string;
  readonly className: string;
  readonly text: string;
  readonly source: string | undefined;
  readonly method: Method | undefined;
};

function isNamedAfter(source: string | undefined, className: string): boolean {
  return source === undefined || path.parse(source).name === outerClassName(className);
}

function sameUnnamedCase(baseText: string, { text, className, source }: Compared): boolean {
  const baseTemplates = templateMethods(baseText, className);
  const templates = templateMethods(text, className);
  if (baseTemplates !== '' || templates !== '') {
    return baseTemplates === templates;
  }
  return isNamedAfter(source, className)
    ? baseText === text
    : classBlock(baseText, className) === classBlock(text, className);
}

function sameTest(baseText: string, compared: Compared): boolean {
  const { name, className, method } = compared;
  return method === undefined
    ? sameUnnamedCase(baseText, compared)
    : testMethod(baseText, name, className)?.text === method.text;
}

function movedFrom(
  baselineRoot: string,
  { source, modulePath, testRoots, projectRoot }: SlowTest,
): string[] {
  const name = path.basename(String(source));
  return testRoots.flatMap((root) => {
    const directory = resolveInside(baselineRoot, inModule(modulePath, root));
    if (directory === undefined || !existsSync(directory)) {
      return [];
    }
    return readdirSync(directory, { recursive: true, encoding: 'utf8' })
      .filter((entry) => path.basename(entry) === name)
      .filter((entry) => readOptional(projectRoot, `${root}/${entry}`) === undefined)
      .map((entry) => readOptional(directory, entry))
      .filter((text) => text !== undefined);
  });
}

function basePath({ modulePath }: SlowTest, source: string | undefined): string | undefined {
  return source === undefined ? undefined : inModule(modulePath, source);
}

function hasBaseClass(
  slow: SlowTest,
  { root, locateClass }: Baseline,
  isSame: (owner: string) => boolean,
): boolean {
  const { className } = slow.testCase;
  const declared = classBlock(String(slow.text), className) !== undefined;
  function isOwner(text: string): boolean {
    return (!declared || classBlock(text, className) !== undefined) && isSame(text);
  }
  const atPath = readOptional(root, basePath(slow, slow.source));
  const owners = atPath === undefined ? movedFrom(root, slow) : [atPath];
  if (owners.some(isOwner)) {
    return true;
  }
  const declaring = readOptional(root, locateClass(className));
  return declaring !== undefined && isOwner(declaring);
}

function inheritedChanged(
  slow: SlowTest,
  { source, className, method }: InheritedMethod,
  baseline: Baseline,
): boolean {
  const { testCase } = slow;
  const superclass = superclassOf(String(slow.text), testCase.className);
  const baseDeclaring = readOptional(baseline.root, basePath(slow, source));
  return (
    baseDeclaring === undefined ||
    testMethod(baseDeclaring, testCase.name, className)?.text !== method.text ||
    !hasBaseClass(slow, baseline, (owner) => superclassOf(owner, testCase.className) === superclass)
  );
}

export function isChanged(slow: SlowTest, baseline: Baseline): boolean {
  const { source, text, method, declaring } = slow;
  if (declaring !== undefined) {
    return inheritedChanged(slow, declaring, baseline);
  }
  if (text === undefined) {
    return readOptional(baseline.root, basePath(slow, source)) !== undefined;
  }
  const { name, className } = slow.testCase;
  const compared = { name, className, text, source, method };
  return !hasBaseClass(slow, baseline, (owner) => sameTest(owner, compared));
}
