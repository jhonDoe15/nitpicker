import { writeFileSync } from 'node:fs';
import path from 'node:path';
import { useGitFixtures } from '../../../../../core/diff/git/test-support/git-repository.mts';
import { SPRING_ARCH_REPORT, readSpringArchFindings } from '../spring-arch.mts';
import type { ArchFinding, ArchViolation } from '../spring-arch-types.mts';
import type { ArchResolve } from '../../spring/__tests__/spring-arch-project.mts';

const { temporaryRoot } = useGitFixtures();

export type Excepted = (rule: string, file: string | undefined) => boolean;

export const ROOT = 'com.shop';
export function read(
  violations: readonly ArchViolation[],
  resolvePath: ArchResolve = (className) => `src/${className}.java`,
  isExcepted?: Excepted,
): ArchFinding[] {
  const reportRoot = temporaryRoot('nitpicker-spring-arch-');
  writeFileSync(
    path.join(reportRoot, SPRING_ARCH_REPORT),
    JSON.stringify({ root: ROOT, violations }),
  );
  return readSpringArchFindings(reportRoot, {
    resolvePath,
    spring: true,
    demoModule: false,
    ...(isExcepted === undefined ? {} : { isExcepted }),
  });
}

export function violation(
  rule: string,
  className: string,
  detail = '',
  fileName = '',
): ArchViolation {
  return { rule, className, fileName, detail };
}

export function exceptionRoute(rule: string, file: string): string {
  return `If this is intended, add {"rule":"archunit/${rule}","paths":["${file}"],"reason":"..."} to "exceptions" in nitpicker.config.json.`;
}
