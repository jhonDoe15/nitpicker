import { withProject } from '../model/project-model.mts';
import type { FixContext, Project } from '../typed/project-types.mts';

export const MEMORY_ROOT = '/nitpicker-memory-project';

export type MemoryFiles = Readonly<Record<string, string>>;

export function memoryContext(files: MemoryFiles, overrides: Partial<FixContext> = {}): FixContext {
  const texts = new Map(Object.entries(files));
  return {
    projectRoot: MEMORY_ROOT,
    files: [...texts.keys()].map((path) => ({ path })),
    read: (name) => texts.get(name),
    accepts: () => true,
    ...overrides,
  };
}

export function inMemory<T>(
  files: MemoryFiles,
  work: (project: Project, context: FixContext) => T,
  overrides: Partial<FixContext> = {},
): T {
  const context = memoryContext(files, overrides);
  return withProject(context, (project) => work(project, context));
}
