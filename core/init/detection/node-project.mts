import { describePackageManager } from '../support/install-commands.mts';
import type { InitProject } from '../init-types.mts';
import { textOf } from '../../../shared/values/readers.mts';
import { typescriptRuntime } from '../../languages/typescript-runtime.mts';
import { DESCRIPTORS } from '../../languages/descriptors.mts';

const runnerIn: (projectRoot: string) => { readonly runner: unknown } =
  typescriptRuntime.detectTestRunner;
const runnerNames: Readonly<Record<string, string>> = DESCRIPTORS.typescript.settings.runnerNames;

const LABELS: Readonly<Record<string, string>> = {
  typescript: 'TypeScript',
  javascript: 'JavaScript',
};

export function describeNodeProject(projectRoot: string, preset: string): InitProject {
  const testRunner = textOf(runnerIn(projectRoot).runner);
  const react = preset === 'typescript' && typescriptRuntime.hasScopePackage(projectRoot, 'react');
  const packageManager = describePackageManager(projectRoot);
  return {
    preset,
    family: 'node',
    packageManager,
    testRunner,
    notes: [],
    summary: [
      `${textOf(LABELS[preset])}${react ? ' with React' : ''}`,
      packageManager.name,
      runnerNames[testRunner],
    ].join(', '),
  };
}
