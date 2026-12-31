import { existsSync, statSync } from 'node:fs';
import path from 'node:path';
import { projectFilesUnder } from '../../../../../shared/project-files/project-files.mts';
import { SKIPPED_DIRECTORIES } from '../java-sources.mts';
import { BINARY_EXTENSIONS } from '../project-texts.mts';

export const DOCUMENT = /\.(?:md|markdown|adoc|rst|html?)$/iu;
const BUILD_FILES = ['pom.xml', 'build.gradle', 'build.gradle.kts'];
const NEVER_READ = new Set(['.git', '.gradle', 'node_modules']);
const OWN_FILE = /(?:^|\/)(?:\.nitpicker\/|(?:build|target)\/nitpicker[^/]*\/|\.?nitpicker[^/]*$)/u;
const MAX_BYTES = 2 * 1024 * 1024;

function isBuildOutput(directory: string): boolean {
  const name = path.basename(directory);
  return (
    NEVER_READ.has(name) ||
    (SKIPPED_DIRECTORIES.has(name) &&
      BUILD_FILES.some((file) => existsSync(path.join(directory, '..', file))))
  );
}

export function isOwnFile(file: string): boolean {
  return OWN_FILE.test(file);
}

export function textFilesUnder(projectRoot: string, isRead: (file: string) => boolean): string[] {
  return projectFilesUnder(projectRoot, { skipDirectory: isBuildOutput }).filter(
    (file) =>
      !BINARY_EXTENSIONS.has(path.extname(file).toLowerCase()) &&
      !isOwnFile(path.relative(projectRoot, file).replaceAll('\\', '/')) &&
      isRead(file) &&
      existsSync(file) &&
      statSync(file).size <= MAX_BYTES,
  );
}
