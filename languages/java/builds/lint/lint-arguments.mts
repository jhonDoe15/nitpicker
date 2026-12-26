import { existsSync, statSync } from 'node:fs';
import path from 'node:path';
import { factOrThrow, jarFacts } from '../jar-facts/jar-facts.mts';
import type { LintPlan } from '../typed/lint-plan.mts';
import { optionalText } from '../../../../shared/values/readers.mts';
import { languageLevel, lintCompatible, lintCompiler } from '../javac/javac-options.mts';

export const MAIN_CATEGORIES = '-Xlint:rawtypes,unchecked,deprecation,removal,cast';
export const TEST_CATEGORIES = '-Xlint:rawtypes,unchecked,removal,cast';
const LINT_FLAGS = [
  '-Xmaxwarns',
  '100000',
  '-Xmaxerrs',
  '100',
  '-implicit:none',
  '-XDshould-stop.ifNoError=FLOW',
];

export function isJavaModule(file: string): boolean {
  if (statSync(file).isDirectory()) {
    return existsSync(path.join(file, 'module-info.class'));
  }
  if (!file.endsWith('.jar')) {
    return false;
  }
  const read = jarFacts.scanOf(file);
  return read.kind === 'scan' && factOrThrow(read.scan.javaModule);
}

function lookupPath({
  modular,
  classDirectory,
  libraries,
}: {
  readonly modular: boolean | string;
  readonly classDirectory: string;
  readonly libraries: readonly string[];
}): string[] {
  const existing = libraries.filter((library) => existsSync(library));
  if (modular === false) {
    return ['-cp', [classDirectory, ...existing].join(path.delimiter)];
  }
  const modules =
    modular === 'all' ? existing : existing.filter((library) => isJavaModule(library));
  const plain = existing.filter((library) => !modules.includes(library));
  return [
    ...(modules.length === 0 ? [] : ['--module-path', modules.join(path.delimiter)]),
    ...(plain.length === 0 ? [] : ['-cp', plain.join(path.delimiter)]),
  ];
}

export function lombokPath(plan: Pick<LintPlan, 'processorPath'>): string[] {
  return plan.processorPath.filter(
    (entry) => existsSync(entry) && path.basename(entry).startsWith('lombok'),
  );
}

export function lintArguments(
  plan: LintPlan,
  { classes, modular }: { readonly classes: string; readonly modular: boolean | string },
): string[] {
  const lombok = lombokPath(plan);
  return [
    optionalText(plan['lintCategories']) ?? MAIN_CATEGORIES,
    ...LINT_FLAGS,
    '-encoding',
    plan.compiler.encoding ?? 'UTF-8',
    '-d',
    classes,
    ...lookupPath({ modular, classDirectory: plan.classDirectory, libraries: plan.classpath }),
    ...(lombok.length === 0 ? ['-proc:none'] : ['-processorpath', lombok.join(path.delimiter)]),
    ...languageLevel(lintCompiler(plan)),
    ...lintCompatible(lintCompiler(plan).args),
  ];
}
