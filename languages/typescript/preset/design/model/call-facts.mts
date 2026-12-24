import path from 'node:path';
import { callRows } from '../../../../../shared/engine/model/call-facts.mts';
import { fieldOf, textOf } from '../../../../../shared/values/readers.mts';
import { projectFilePaths } from '../../../../../shared/project-files/project-files.mts';
import { isPackageReportFolder } from '../../layout/code-files/report-folders.mts';
import { globMatcher, toPosix } from '../../unused-api/test-only/typed/layout-views.mts';
import type { PackagesInfo } from '../../unused-api/workspace/workspace-types.mts';
import type { DesignFacts } from '../design-types.mts';
import type { DesignLayout, Frameworks } from '../typed/views.mts';
import { PAGE_FILE } from './outside-importers.mts';
import { modelPackages } from './model-facts.mts';

type Request = {
  readonly projectRoot: string;
  readonly packagesInfo: PackagesInfo;
  readonly layout: DesignLayout;
  readonly frameworks: Frameworks | undefined;
  readonly environment: NodeJS.ProcessEnv;
  readonly importers: readonly string[];
};

const SOURCE = /(?<!\.d)\.(?:[cm]?[jt]s|[jt]sx|vue|svelte|astro|mdx)$/u;
const LIBRARY_FIELDS = ['exports', 'types', 'typings', 'module', 'main'];

/** The files of `bin` without a source ending, which only their first line marks as scripts. */
function plainCommands({ projectRoot, packagesInfo }: Request): string[] {
  return packagesInfo.packages.flatMap(({ dir, manifest }) => {
    const bin = fieldOf(manifest, 'bin');
    const named = typeof bin === 'object' && bin !== null ? Object.values(bin) : [bin];
    return named
      .filter((file) => typeof file === 'string')
      .filter((file) => path.extname(file) === '')
      .map((file) => toPosix(path.relative(projectRoot, path.join(dir, file))));
  });
}

function publishedDirectories({ projectRoot, packagesInfo }: Request): (file: string) => boolean {
  const packages = packagesInfo.packages
    .map(({ dir, manifest }) => ({
      dir: toPosix(path.relative(projectRoot, dir)),
      published:
        fieldOf(manifest, 'private') !== true &&
        LIBRARY_FIELDS.some((field) => fieldOf(manifest, field) !== undefined),
    }))
    .toSorted((left, right) => right.dir.length - left.dir.length);
  return (file) =>
    packages.find(({ dir }) => dir === '' || file.startsWith(`${dir}/`))?.published === true;
}

type RowFilter = {
  readonly judged: ReadonlySet<string>;
  readonly published: (file: string) => boolean;
};

function reportable(list: readonly unknown[], { judged, published }: RowFilter): unknown[] {
  return list.filter((row) => {
    const file = textOf(fieldOf(row, 'file'));
    return judged.has(file) && !(fieldOf(row, 'exported') === true && published(file));
  });
}

export function withCallFacts(facts: DesignFacts, request: Request): DesignFacts {
  const { projectRoot, layout, frameworks, environment, importers } = request;
  const all = projectFilePaths(projectRoot, { skipDirectory: isPackageReportFolder });
  const files = all.filter((file) => SOURCE.test(file));
  const called = [...(layout.entryPoints ?? []), ...(frameworks?.defaultExports ?? [])].map(
    (glob) => globMatcher(glob),
  );
  const judged = new Set(facts.modules.map(({ file }) => file));
  const published = publishedDirectories(request);
  const rows = callRows({
    projectRoot,
    environment,
    files,
    tests: files.filter((file) => layout.isTestPath(file) || layout.isTestFile(file)),
    entries: files.filter((file) => called.some((matcher) => matcher.test(file))),
    packages: modelPackages(files, request),
    callers: [
      ...all.filter((file) => PAGE_FILE.test(file)),
      ...plainCommands(request),
      ...importers,
    ],
  });
  const filter = { judged, published };
  return {
    ...facts,
    unused: reportable(rows.unused, filter),
    needless: reportable(rows.needless, filter),
    steps: reportable(rows.steps, filter),
    unread: reportable(rows.unread, filter),
  };
}
