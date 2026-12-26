import { mkdtempSync, rmSync } from 'node:fs';
import path from 'node:path';
import { ancestorDirectories, writeNewLines } from '../../../../../../shared/filesystem.mts';
import { hasRepositoryMarker } from '../../../../../../shared/project-files/tree-walk.mts';
import { projectFilesUnder } from '../../../../../../shared/project-files/project-files.mts';
import { runTemporaryFolder } from '../../../../../../shared/processes/run-folder/run-folder.mts';
import { memoized } from '../../../../../../shared/values/caching/memoized.mts';
import { perLayout, readLayout } from '../../../head-policy.mts';
import type { EngineRule } from '../typed/rule-facts.mts';

const SEPARATOR = '\0';
const CODE = /\.[cm]?[jt]sx?$/u;

const TEST_PATH =
  /(?:^|\/)(?:test|tests|__tests__|__mocks__|test-support|e2e|fixtures|__fixtures__)\/|\.(?:test|spec)\.[^/]+$/u;

function isTestSourceIn(directory: string, fileName: string): boolean {
  const relative = path.relative(directory, fileName).replaceAll('\\', '/');
  return TEST_PATH.test(relative) || readLayout().isTestFile(relative);
}

function posix(file: string): string {
  return file.replaceAll('\\', '/');
}

const listingTop = memoized((root: string): string => {
  const directory = path.resolve(root);
  return ancestorDirectories(directory).find(hasRepositoryMarker) ?? directory;
});

const listingFolders = memoized((_process: NodeJS.Process): string[] => {
  const folders: string[] = [];
  process.once('exit', () => {
    for (const folder of folders) {
      rmSync(folder, { force: true, recursive: true });
    }
  });
  return folders;
});

type Listing = { readonly directory: string; readonly top: string; readonly parent: string };

const codeFilesIn = memoized((run: string): string[] => {
  const [top = ''] = run.split(SEPARATOR);
  return projectFilesUnder(top).filter((file) => CODE.test(file));
});

function writeListing({ directory, top, parent }: Listing): string {
  const folder = mkdtempSync(path.join(parent, 'nitpicker-test-sources-'));
  listingFolders(process).push(folder);
  const target = path.join(folder, 'test-sources.tsv');
  const files = codeFilesIn([top, parent].join(SEPARATOR));
  const lines = files.map(
    (file) => `${isTestSourceIn(directory, file) ? '1' : '0'}\t${posix(file)}`,
  );
  writeNewLines(target, [posix(directory), ...lines], (line) => line);
  return target;
}

const listings = perLayout(() =>
  memoized((key: string): string => {
    const [directory = '', top = '', parent = ''] = key.split(SEPARATOR);
    return writeListing({ directory, top, parent });
  }),
);

export function testSourcesFact(root: string): Record<string, string> {
  const directory = path.resolve(root);
  const key = [directory, listingTop(directory), runTemporaryFolder()].join(SEPARATOR);
  return { 'test-sources': listings()(key) };
}

export const TEST_SOURCES: EngineRule = {
  facts: (_filename, _options, { root }) => testSourcesFact(root),
  sharedFacts: true,
};
