import { resolveComparison } from '../../diff/git/repository/git.mts';
import { branchOff } from '../../diff/git/test-support/branch-off.mts';
import { useGitFixtures } from '../../diff/git/test-support/git-repository.mts';
import { wrappedCall } from '../../../languages/java/conventions/measures/test-support/wrapped-call.mts';
import { resolveHeadPolicy } from '../../../languages/typescript/preset/head-policy.mts';
import { comparedConventions, followedConventions } from './compare-policy.mts';
import type { NitpickerConfig } from '../../../shared/values/config-types.mts';
import type { ComparedResult } from '../typed/convention-types.mts';

export type Files = Readonly<Record<string, string>>;

export const HEADER = "Following this project's conventions:\n";
export const PALANTIR_CODE = wrappedCall({ step: 4, last: 100 });
export const GOOGLE_CODE = wrappedCall({ step: 2, last: 85 });
export const GOOGLE_OPTIONS = ['skipReflowingLongStrings'];
export const CHECKSTYLE_PATH = 'config/checkstyle/checkstyle.xml';

/** Ten Java files of the same code: enough voting files for a measured formatter. */
export function javaFiles(code: string, count = 10): Files {
  return Object.fromEntries(
    Array.from({ length: count }, (_, index) => [`src/main/java/a/A${String(index)}.java`, code]),
  );
}

/** Resolves the conventions of a git fixture: `follow` for a snapshot, `compare` for a branch off a base. */
export function useJavaStyleFixtures(): {
  readonly follow: (config: NitpickerConfig, files: Files) => ComparedResult;
  readonly compare: (config: NitpickerConfig, base: Files, branch: Files) => ComparedResult;
} {
  const { createGitRepository } = useGitFixtures();
  return {
    follow: (config, files) => {
      const { root } = createGitRepository(files);
      return followedConventions({
        config,
        currentProjectRoot: root,
        headPolicy: resolveHeadPolicy(config, root),
      });
    },
    compare: (config, base, branch) => {
      const { root } = createGitRepository(base);
      branchOff(root, branch);
      return comparedConventions({
        root,
        config,
        resolvers: { resolveComparison, resolveHeadPolicy },
      });
    },
  };
}
