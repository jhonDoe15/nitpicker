import { committedRepository } from '../../../../../core/test-support/gate-repository.mts';

export {
  commitBranch,
  createWorkspace,
  gate,
  newFindings,
  removeWorkspace,
  toolErrors,
} from '../../../../../core/test-support/gate-repository.mts';

/** A Git repository in the workspace with `main` committed from these files. */
export const rustRepository: (
  workspace: string,
  files: Readonly<Record<string, string>>,
) => string = committedRepository;
