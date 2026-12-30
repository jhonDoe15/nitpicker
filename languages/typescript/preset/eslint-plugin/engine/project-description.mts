import { mkdtempSync, rmSync, writeFileSync } from 'node:fs';
import path from 'node:path';
import { ancestorDirectories, writeNewLines } from '../../../../../shared/filesystem.mts';
import {
  HEAD_POLICY_ENV,
  readHeadPolicyFile,
  readHeadPolicySource,
} from '../../../../../shared/head-policy.mts';
import { runTemporaryFolder } from '../../../../../shared/processes/run-folder/run-folder.mts';
import { projectFilesUnder } from '../../../../../shared/project-files/project-files.mts';
import { hasRepositoryMarker } from '../../../../../shared/project-files/tree-walk.mts';
import { resolveTestTimeouts } from '../../../../../shared/test-timeouts/resolve.mts';
import { memoized } from '../../../../../shared/values/caching/memoized.mts';
import { fieldOf, fieldsOf, listOf } from '../../../../../shared/values/readers.mts';
import { setupFilesIn } from '../../eslint-config/test-honesty/setup-files.mts';
import { LOGGER_LIBRARIES } from '../../libraries/logger-libraries.mts';
import { VALIDATION_LIBRARIES } from '../../libraries/validation-libraries.mts';
import { DEFAULT_TEST_RUNNER } from '../../test-runner/runners.mts';
import { recordedTestRunner } from '../../test-runner/vocabulary/runner-vocabulary.mts';
import type { FactProject } from './typed/rule-facts.mts';

const SEPARATOR = '\0';

type Policy = Readonly<Record<string, unknown>>;

type Described = {
  readonly folder: string;
  readonly root: string;
  readonly base?: string | undefined;
  readonly policyFile: string;
};

const folderIn = memoized((parent: string): string => {
  const folder = mkdtempSync(path.join(parent, 'nitpicker-lint-project-'));
  process.once('exit', () => {
    rmSync(folder, { force: true, recursive: true });
  });
  return folder;
});

function newFile(folder: string, name: string): string {
  return path.join(mkdtempSync(path.join(folder, 'told-')), name);
}

const listings = memoized((key: string): string => {
  const [folder = '', top = ''] = key.split(SEPARATOR);
  const file = newFile(folder, 'files.txt');
  writeNewLines(file, projectFilesUnder(top), (listed) => listed.replaceAll('\\', '/'));
  return file;
});

const topOf = memoized(
  (root: string): string => ancestorDirectories(root).find(hasRepositoryMarker) ?? root,
);

function timeoutTiers(policy: Policy, project?: string) {
  const [unit, integration] = [false, true].map((isIntegration) => {
    const limits = resolveTestTimeouts(policy, {
      project,
      language: policy['preset'] === 'javascript' ? 'javascript' : 'typescript',
      integration: isIntegration,
    });
    return { test: limits.testDeclarationCeilingMs, hook: limits.hookDeclarationCeilingMs };
  });
  return { unit, integration };
}

function timeouts(policy: Policy) {
  const configured = fieldOf(fieldOf(fieldOf(policy, 'tools'), 'tests'), 'timeouts');
  const parts = Object.entries(fieldsOf(fieldOf(configured, 'projects')));
  return {
    tiers: timeoutTiers(policy),
    parts: parts.map(([name, part]) => ({
      name,
      include: listOf(fieldOf(part, 'include')),
      tiers: timeoutTiers(policy, name),
    })),
  };
}

function describe({ folder, root, base, policyFile }: Described): string {
  const policy = readHeadPolicyFile({ [HEAD_POLICY_ENV]: policyFile });
  const file = newFile(folder, 'project.json');
  const description = {
    root,
    ...(base === undefined ? {} : { base }),
    ...(policyFile === '' ? {} : { policy: policyFile }),
    listing: listings([folder, topOf(root)].join(SEPARATOR)),
    setupFiles: setupFilesIn(root, recordedTestRunner(policy) ?? DEFAULT_TEST_RUNNER),
    timeouts: timeouts(policy),
    libraries: { validation: VALIDATION_LIBRARIES, logger: LOGGER_LIBRARIES },
  };
  writeFileSync(file, JSON.stringify(description));
  return file;
}

const parseDescribed: (text: string) => Described = JSON.parse;
const descriptions = memoized((key: string): string => {
  const [described = '{}'] = key.split(SEPARATOR);
  return describe(parseDescribed(described));
});

/**
 * The file that tells the engine about the project a lint is about, so that it can work out what its rules need to
 * know of each file: the policy, the files of the repository around it, and what only nitpicker reads or resolves.
 * It is written once for each run and policy: a process can outlive the run it wrote for.
 */
export function projectDescription({ root, environment, base }: FactProject): string {
  const described: Described = {
    folder: folderIn(runTemporaryFolder()),
    root: path.resolve(root),
    base,
    policyFile: environment[HEAD_POLICY_ENV] ?? '',
  };
  const { text = '' } = readHeadPolicySource(environment);
  return descriptions([JSON.stringify(described), text].join(SEPARATOR));
}
