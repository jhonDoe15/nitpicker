import path from 'node:path';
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

function workspacePackages(
  files: readonly string[],
  { projectRoot, packagesInfo, layout }: Request,
) {
  if (packagesInfo.packages.length < 2) {
    return [];
  }
  return packagesInfo.packages.flatMap((entry) => {
    const dir = toPosix(path.relative(projectRoot, entry.dir));
    if (dir === '..' || dir.startsWith('../')) {
      return [];
    }
    const matchers = publicEntryGlobs(entry, layout).map((glob) => globMatcher(toPosix(glob)));
    const entries = files.filter((file) =>
      matchers.some((matcher) => matcher.test(toPosix(path.join(projectRoot, file)))),
    );
    return [{ name: entry.name, dir, entries }];
  });
}

export function withModelDepth(facts: DesignFacts, request: Request): DesignFacts {
  const files = facts.modules.map(({ file }) => file);
  const depth = modelDepth({
    language: 'typescript',
    projectRoot: request.projectRoot,
    files,
    packages: workspacePackages(files, request),
    environment: request.environment,
  });
  return { ...facts, depth };
}
