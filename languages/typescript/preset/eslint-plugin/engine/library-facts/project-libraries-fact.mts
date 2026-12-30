import path from 'node:path';
import { HEAD_POLICY_ENV } from '../../../../../../shared/head-policy.mts';
import type { Environment } from '../../../../../../shared/processes/environment.mts';
import { latestOnly } from '../../../../../../shared/values/caching/latest-only.mts';
import { memoized } from '../../../../../../shared/values/caching/memoized.mts';
import { librariesForFile } from '../../../libraries/file-libraries.mts';
import { readHeadPolicy } from '../../../head-policy.mts';
import type { LibraryChoices } from '../../rules/typed/policy-views.mts';

const librariesOfPolicy = memoized(
  (policyFile: string): LibraryChoices | undefined =>
    readHeadPolicy({ [HEAD_POLICY_ENV]: policyFile }).libraries,
);

type Folder = {
  readonly folder: string;
  readonly root: string;
  readonly libraries: LibraryChoices | undefined;
};

const latestFolder = latestOnly(
  ({ folder, root, libraries }: Folder) =>
    librariesForFile({ filename: path.join(folder, 'file'), cwd: root }, libraries),
  (left, right) =>
    left.folder === right.folder && left.root === right.root && left.libraries === right.libraries,
);

export function fileLibraries(
  filename: string,
  { root, environment }: { readonly root: string; readonly environment: Environment },
): LibraryChoices | undefined {
  return latestFolder({
    folder: path.dirname(filename),
    root,
    libraries: librariesOfPolicy(environment[HEAD_POLICY_ENV] ?? ''),
  });
}
