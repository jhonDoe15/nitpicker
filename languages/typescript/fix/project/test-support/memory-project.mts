import type { PlanRequest } from '../plan/lint-recipe.mts';
import { withProject } from '../model/project-model.mts';
import type { FixContext, LintMessage, Project } from '../typed/project-types.mts';

const MEMORY_ROOT = '/nitpicker-memory-project';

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

export type Asked = {
  readonly name: string;
  readonly message: string;
  readonly start?: number;
  readonly messageId?: string;
  readonly accepts?: (name: string) => boolean;
};

export function answered<T>(
  plan: (request: PlanRequest) => T,
  files: MemoryFiles,
  { name, message, start = 0, messageId, accepts = () => true }: Asked,
): T {
  const lint: LintMessage = { messageId, message, line: 1, start, end: undefined };
  return inMemory(files, (project, context) => plan({ context, project, name, message: lint }), {
    accepts,
  });
}
