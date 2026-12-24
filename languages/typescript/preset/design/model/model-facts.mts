import path from 'node:path';
import { fieldOf } from '../../../../../shared/values/readers.mts';
import { modelDepth } from '../../../../../shared/engine/model/model-depth.mts';
import { globMatcher, toPosix } from '../../unused-api/test-only/typed/layout-views.mts';
import { publicEntryGlobs } from '../../unused-api/workspace/entries.mts';
import type { PackagesInfo } from '../../unused-api/workspace/workspace-types.mts';
import type { DesignFacts } from '../design-types.mts';
import type { DesignLayout } from '../typed/views.mts';

type Request = {
  readonly projectRoot: string;
  readonly packagesInfo: PackagesInfo;
  readonly layout: DesignLayout;
  readonly environment: NodeJS.ProcessEnv;
};

const LIBRARY_FIELDS = ['exports', 'types', 'typings', 'module'];

type Listed = { readonly files: readonly string[]; readonly projectRoot: string };

function filesNamed(globs: readonly string[], { files, projectRoot }: Listed): string[] {
  const matchers = globs.map((glob) => globMatcher(toPosix(glob)));
  return files.filter((file) =>
    matchers.some((matcher) => matcher.test(toPosix(path.join(projectRoot, file)))),
  );
}

function entriesOf(entry: PackagesInfo['packages'][number], listed: Listed, layout: DesignLayout) {
  const declared = filesNamed(publicEntryGlobs(entry, layout), listed);
  if (declared.length > 0) {
    return { entries: declared, unmapped: false };
  }
  const index = filesNamed(publicEntryGlobs({ ...entry, manifest: {} }, layout), listed);
  const library = LIBRARY_FIELDS.some((field) => fieldOf(entry.manifest, field) !== undefined);
  return { entries: index, unmapped: index.length === 0 && library };
}

type ModelPackage = {
  readonly name: string;
  readonly dir: string;
  readonly entries: readonly string[];
  readonly unmapped: boolean;
};

export function modelPackages(
  files: readonly string[],
  { projectRoot, packagesInfo, layout }: Omit<Request, 'environment'>,
): ModelPackage[] {
  return packagesInfo.packages.flatMap((entry) => {
    const dir = toPosix(path.relative(projectRoot, entry.dir));
    if (dir === '..' || dir.startsWith('../')) {
      return [];
    }
    return [{ name: entry.name, dir, ...entriesOf(entry, { files, projectRoot }, layout) }];
  });
}

export function withModelDepth(facts: DesignFacts, request: Request): DesignFacts {
  const files = facts.modules.map(({ file }) => file);
  const depth = modelDepth({
    language: 'typescript',
    projectRoot: request.projectRoot,
    files,
    packages: request.packagesInfo.packages.length < 2 ? [] : modelPackages(files, request),
    environment: request.environment,
  });
  return { ...facts, depth };
}
