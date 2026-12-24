import type { PlanRequest } from '../plan/lint-recipe.mts';
import type { LintMessage } from '../typed/project-types.mts';
import { inMemory, type MemoryFiles } from './memory-project.mts';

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
