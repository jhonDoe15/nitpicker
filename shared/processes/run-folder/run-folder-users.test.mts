import { readFileSync } from 'node:fs';
import path from 'node:path';
import { expect, it } from 'vitest';
import { projectFilePaths } from '../../project-files/project-files.mts';

const ROOT = path.resolve(import.meta.dirname, '../../..');
const SOURCE = /^(?:core|shared|languages)\/.+\.m[jt]s$/u;
const TEST_CODE =
  /\.test\.mts$|(?:^|\/)(?:test-support|__tests__|e2e|[\w-]+-e2e|tests|fixtures)\//u;
const SYSTEM_FOLDER = /\bmkdtemp(?:Sync)?\([^;]*?\b(?:tmpdir|realTemporaryDirectory)\(\)/u;

const IN_THE_PARENT = [
  'core/diff/comparison/moved-names/declared/git-sources.mts',
  'core/diff/execution/scheduler/solver-answers.mts',
  'core/diff/git/patches/moves-file.mts',
  'core/diff/git/repository/git.mts',
  'core/projects/policy/base-tree.mts',
  'core/projects/run/execution/parallel-rows.mts',
  'core/projects/run/monorepo.mts',
  'core/diff/git/repository/worktree.mts',
  'core/tooling/build-once/build-once.mts',
  'core/tooling/output-file/output-file.mts',
  'core/tooling/run-listings/run-listings.mts',
  'languages/java/adapters/gradle-wrapper/prestart/gradle-prestart.mts',
  'shared/head-policy.mts',
];
const HOLDS_SOCKETS = [
  'languages/java/builds/host/gradle/gradle-hosts.mts',
  'shared/processes/sockets/local-socket.mts',
];
const NAMES_IT_IN_A_MESSAGE = [
  'languages/typescript/preset/eslint-plugin/rules/test-runtime/temp-paths/no-shared-temp-path-in-tests.mts',
  'languages/typescript/preset/eslint-plugin/rules/unique-names/no-time-only-unique-name.mts',
];
const OUTSIDE_A_RUN = [
  'core/conventions/style-snapshot.mts',
  'core/fix/dry-run/patch.mts',
  'languages/java/fix/errorprone/run/error-prone-step.mts',
  'languages/java/fix/format/formatter-run.mts',
  'languages/java/reference/spring-config-messages.mts',
  'languages/java/reference/tool-text/tool-text.mts',
  'languages/python/fix/python-fix-session.mts',
  'languages/typescript/fix/dead-code/knip-fix-step.mts',
  'languages/typescript/fix/eslint-fix.mts',
  'languages/typescript/preset/eslint-config/react/rules/filters/react-project-lint.mts',
  'languages/typescript/reference/eslint-inventory.mts',
];

it('has every analyzer make its temporary folders in the folder of the run', () => {
  const users = projectFilePaths(ROOT).filter(
    (file) =>
      SOURCE.test(file) &&
      !TEST_CODE.test(file) &&
      SYSTEM_FOLDER.test(readFileSync(path.join(ROOT, file), 'utf8')),
  );

  expect(users.toSorted()).toEqual(
    [...IN_THE_PARENT, ...HOLDS_SOCKETS, ...NAMES_IT_IN_A_MESSAGE, ...OUTSIDE_A_RUN].toSorted(),
  );
});
