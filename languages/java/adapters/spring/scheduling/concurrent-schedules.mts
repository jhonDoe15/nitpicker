import { readFileSync } from 'node:fs';
import path from 'node:path';
import { blankComments } from '../../review-rules/java-sources.mts';
import { placeholderDefault } from '../spring-secrets.mts';
import { parseProperties, parseYaml, relaxKey } from '../spring-config-parser.mts';
import { projectFilesUnder } from '../../../../../shared/project-files/project-files.mts';

const SOURCE = /\.(?:java|kt)$/u;
const CONFIG = /(?:^|\/)application(?:-[^/]+)?\.(properties|ya?ml)$/u;
const TEST_PATH = /(?:^|\/)src\/(?:test|testFixtures|integrationTest)\//u;
const PER_TASK_SCHEDULER = /\bSimpleAsyncTaskScheduler(?:Builder)?\b/u;
const VIRTUAL_THREADS = 'spring.threads.virtual.enabled';

function virtualThreads(file: string, extension: string): boolean {
  const parse = extension === 'properties' ? parseProperties : parseYaml;
  return parse(readFileSync(file, 'utf8')).some((document) =>
    document.entries.some(
      (entry) =>
        relaxKey(entry.key) === relaxKey(VIRTUAL_THREADS) &&
        placeholderDefault(entry.value).toLowerCase() === 'true',
    ),
  );
}

function startsEachRunOnItsOwnThread(projectRoot: string, file: string): boolean {
  const relative = path.relative(projectRoot, file).replaceAll('\\', '/');
  if (TEST_PATH.test(relative)) {
    return false;
  }
  const extension = CONFIG.exec(relative)?.[1];
  if (extension !== undefined) {
    return virtualThreads(file, extension);
  }
  return (
    SOURCE.test(relative) && PER_TASK_SCHEDULER.test(blankComments(readFileSync(file, 'utf8')))
  );
}

export function schedulesConcurrently(projectRoot: string): boolean {
  return projectFilesUnder(projectRoot).some((file) =>
    startsEachRunOnItsOwnThread(projectRoot, file),
  );
}
