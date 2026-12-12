import { goRepository } from '../../../../go/adapters/e2e/test-support/go-e2e-support.mts';

export {
  commitBranch,
  createWorkspace,
  gate,
  newFindings,
  removeWorkspace,
  toolErrors,
} from '../../../../go/adapters/e2e/test-support/go-e2e-support.mts';

/** A Git repository in the workspace with `main` committed from these files. */
export const rustRepository: (
  workspace: string,
  files: Readonly<Record<string, string>>,
) => string = goRepository;
