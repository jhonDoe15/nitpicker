import { existsSync, readFileSync, realpathSync } from 'node:fs';
import path from 'node:path';
import type { LintPlan } from '../../typed/lint-plan.mts';
import { MAIN_CATEGORIES } from '../lint-arguments.mts';

const IDENTITY_FROM = 25;
const ON_BY_DEFAULT = ['dep-ann', 'strictfp', 'removal'];
const JAVA_VERSION = /^JAVA_VERSION="(?:1\.)?(\d+)/mu;

export function javacHome(javac: string): string | undefined {
  return path.isAbsolute(javac) && existsSync(javac)
    ? path.dirname(path.dirname(realpathSync(javac)))
    : undefined;
}

export function javacMajor(home: string): number | undefined {
  const release = path.join(home, 'release');
  const version = JAVA_VERSION.exec(existsSync(release) ? readFileSync(release, 'utf8') : '')?.[1];
  return version === undefined ? undefined : Number(version);
}

function lockCategory(major: number): string {
  return major >= IDENTITY_FROM ? 'identity' : 'synchronization';
}

export function lintedCategories(plan: LintPlan, major: number): ReadonlySet<string> {
  const option =
    typeof plan['lintCategories'] === 'string' ? plan['lintCategories'] : MAIN_CATEGORIES;
  return new Set([
    ...option.replace(/^-Xlint:/u, '').split(','),
    ...ON_BY_DEFAULT,
    lockCategory(major),
  ]);
}
