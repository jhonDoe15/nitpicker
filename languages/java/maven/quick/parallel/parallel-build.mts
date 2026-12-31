import { readFileSync, rmSync } from 'node:fs';
import path from 'node:path';
import { ancestorDirectories, isFile } from '../../../../../shared/filesystem.mts';
import type { JavaEnvironment } from '../../../adapters/typed/java-values.mts';
import { heapBytes, toolSlots } from '../../parallel/slots/tool-slots.mts';
import type { MavenModule } from '../../typed/maven-values.mts';
import { dependencyFolder } from '../maven-build-arguments.mts';
import { hasHiddenLinks } from './module-links.mts';

const THREADS = /(?:^|\s)["']?(?:-T|--threads)/u;
const LEAST_HEAP_PER_THREAD = 512 * 1024 ** 2;

export type ReactorModule = Pick<
  MavenModule,
  'basedir' | 'buildDirectory' | 'coordinates' | 'links' | 'packaging' | 'parallelPlugins'
>;
type ThreadsRequest = {
  readonly projectRoot: string;
  readonly reactor: readonly ReactorModule[];
  readonly environment: JavaEnvironment;
};

function mavenSetting(projectRoot: string, name: string): string {
  const file = ancestorDirectories(projectRoot)
    .map((folder) => path.join(folder, '.mvn', name))
    .find(isFile);
  return file === undefined ? '' : readFileSync(file, 'utf8');
}

function heapThreads({ projectRoot, environment }: ThreadsRequest): number {
  const options = [mavenSetting(projectRoot, 'jvm.config'), environment['MAVEN_OPTS'] ?? ''];
  const heap = heapBytes(options.flatMap((text) => text.split(/\s+/u)));
  return heap === undefined ? Infinity : Math.floor(heap / LEAST_HEAP_PER_THREAD);
}

function setsThreads({ projectRoot, environment }: ThreadsRequest): boolean {
  return [mavenSetting(projectRoot, 'maven.config'), environment['MAVEN_ARGS'] ?? ''].some((text) =>
    THREADS.test(text),
  );
}

export function threadArguments(request: ThreadsRequest, slots = toolSlots()): string[] {
  const { reactor } = request;
  const compiled = reactor.filter(({ packaging }) => packaging !== 'pom').length;
  const threads = Math.min(slots, compiled, heapThreads(request));
  return threads > 1 &&
    reactor.every(({ parallelPlugins }) => parallelPlugins) &&
    !hasHiddenLinks(reactor) &&
    !setsThreads(request)
    ? ['--threads', String(threads)]
    : [];
}

export function wasStopped(error: unknown): boolean {
  return error instanceof Error && ('timedOut' in error || 'interrupted' in error);
}

export function withSequentialRetry(
  threads: readonly string[],
  { work, build }: { readonly work: string; readonly build: (threads: readonly string[]) => void },
): void {
  try {
    build(threads);
  } catch (error) {
    if (threads.length === 0 || wasStopped(error)) {
      throw error;
    }
    rmSync(dependencyFolder(work), { recursive: true, force: true });
    build([]);
  }
}
