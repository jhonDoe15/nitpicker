import { HEAD_POLICY_ENV } from '../../../../../../shared/head-policy.mts';
import type { Environment } from '../../../../../../shared/processes/environment.mts';
import { memoized } from '../../../../../../shared/values/caching/memoized.mts';
import { librariesForFile } from '../../../libraries/file-libraries.mts';
import { readHeadPolicy } from '../../../head-policy.mts';
import type { LibraryChoices } from '../../rules/typed/policy-views.mts';

const librariesOfPolicy = memoized(
  (policyFile: string): LibraryChoices | undefined =>
    readHeadPolicy({ [HEAD_POLICY_ENV]: policyFile }).libraries,
);

export function fileLibraries(
  filename: string,
  { root, environment }: { readonly root: string; readonly environment: Environment },
): LibraryChoices | undefined {
  return librariesForFile(
    { filename, cwd: root },
    librariesOfPolicy(environment[HEAD_POLICY_ENV] ?? ''),
  );
}
