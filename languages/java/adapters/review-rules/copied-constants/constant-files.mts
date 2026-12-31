import path from 'node:path';
import { globMatcher } from '../../../../../shared/paths/glob.mts';
import { ownFilesOf } from '../../../builds/paths/module-path.mts';
import {
  type MainSourceOptions,
  pathInside,
  sourceFilesUnder,
  sourceRootsOf,
} from '../java-sources.mts';

type Matcher = { test: (file: string) => boolean };
type Listing = {
  readonly others: readonly string[];
  readonly extensions: readonly string[];
  readonly excluded: readonly Matcher[];
};

function filesUnder(
  projectRoot: string,
  roots: readonly string[],
  { others, extensions, excluded }: Listing,
): string[] {
  const ownFiles = ownFilesOf(projectRoot, others);
  const files = [...new Set(roots)].flatMap((root) =>
    sourceFilesUnder(pathInside(projectRoot, root), extensions)
      .map((full) => path.relative(projectRoot, full).replaceAll('\\', '/'))
      .filter(ownFiles(root)),
  );
  return [...new Set(files)].filter((file) => !excluded.some((matcher) => matcher.test(file)));
}

export function constantFiles(
  projectRoot: string,
  { projects, kotlin, policy }: MainSourceOptions,
): { readonly main: string[]; readonly tests: string[] } {
  function rootsOf(test: boolean): string[] {
    return projects.flatMap((project) => sourceRootsOf(project, { kotlin, test }));
  }
  const [main, tests] = [rootsOf(false), rootsOf(true)];
  const listing = {
    extensions: kotlin ? ['.java', '.kt'] : ['.java'],
    excluded: (policy?.exclude ?? []).map((glob) => globMatcher(glob)),
  };
  const testFiles = filesUnder(projectRoot, tests, { ...listing, others: main });
  return {
    main:
      testFiles.length === 0 ? [] : filesUnder(projectRoot, main, { ...listing, others: tests }),
    tests: testFiles,
  };
}
