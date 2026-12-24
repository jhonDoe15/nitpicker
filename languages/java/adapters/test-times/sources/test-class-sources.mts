import { existsSync, readFileSync } from 'node:fs';
import path from 'node:path';
import { resolveInside } from '../../../../../shared/conventions/read-inside.mts';
import { sourceLocator } from '../../source-locator/source-locator.mts';
import { declaredPackage } from '../../../../../core/diff/comparison/moved-names/declared/declared-package.mts';
import { sourceFilesUnder } from '../../review-rules/java-sources.mts';
import { sourceOf } from '../integration-tests.mts';
import { topLevelClasses } from './class-ranges.mts';

export type LocateClass = (className: string) => string | undefined;

const TEST_SOURCES = ['.java', '.kt', '.groovy'];
const LISTING = { skipped: new Set<string>(), includeIgnored: false };
const NESTED_CLASSES = /\$.*$/su;

function topLevelTypes(text: string): string[] {
  const owner = declaredPackage(text);
  return topLevelClasses(text).map(({ name }) => [owner, name].filter(Boolean).join('.'));
}

function declaredIn(projectRoot: string, testRoot: string): [string, string][] {
  const directory = resolveInside(projectRoot, testRoot);
  if (directory === undefined || !existsSync(directory)) {
    return [];
  }
  return sourceFilesUnder(directory, TEST_SOURCES, LISTING).flatMap((file) => {
    const source = `${testRoot}/${path.relative(directory, file).replaceAll('\\', '/')}`;
    return topLevelTypes(readFileSync(file, 'utf8')).map((name): [string, string] => [
      name,
      source,
    ]);
  });
}

function declaringSources(projectRoot: string, testRoots: readonly string[]): Map<string, string> {
  return new Map(testRoots.flatMap((testRoot) => declaredIn(projectRoot, testRoot)).reverse());
}

export function testClassLocator(projectRoot: string, testRoots: readonly string[]): LocateClass {
  const locate = sourceLocator(projectRoot, testRoots);
  let declaring: Map<string, string> | undefined;
  return (className) => {
    const named = sourceOf(locate, className);
    if (named !== undefined) {
      return named;
    }
    declaring ??= declaringSources(projectRoot, testRoots);
    return declaring.get(className.replace(NESTED_CLASSES, ''));
  };
}
