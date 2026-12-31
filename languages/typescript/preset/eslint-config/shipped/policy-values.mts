import path from 'node:path';
import { usedTestRunnerValues } from './runner-values.mts';
import type { Environment } from '../../../../../shared/processes/environment.mts';
import { CARRIED_VARIABLE } from '../production/carried-variable.mts';
import { stylingApproachFor } from '../react/react-styling.mts';
import { isReactProject, reactMajorOf, testsCleanUpAutomatically } from '../scope-support.mts';
import { securityFactsFor } from '../policy/security-facts.mts';
import { checkedJavascript } from '../policy/untyped-javascript.mts';
import { validationBehavior } from '../../libraries/project-libraries.mts';
import { textOf } from '../../../../../shared/values/readers.mts';
import type { HeadLayout, HeadPolicy } from '../../typed/head-policy-types.mts';

/** A project to lint by nitpicker's own policy. The layout's test globs name the files a runner finds by a regex. */
export type Shipped = {
  readonly root: string;
  readonly policy: HeadPolicy;
  readonly layout: HeadLayout;
  readonly environment: Environment;
};

function reactValues({ root, policy, layout }: Shipped): object {
  const { react } = policy;
  if (!isReactProject({ projectRoot: root, react })) {
    return { reactVersion: undefined, manualCleanup: false, styling: undefined };
  }
  const major = react['major'] === undefined ? reactMajorOf(root) : textOf(react['major']);
  const cleansUp = react['autoCleanup'];
  return {
    reactVersion: major === undefined ? undefined : `${String(major)}.0.0`,
    manualCleanup: !(typeof cleansUp === 'boolean' ? cleansUp : testsCleanUpAutomatically(root)),
    styling: stylingApproachFor({ projectRoot: root, react, layout }),
  };
}

function javascriptValues({ root, layout }: Shipped): object {
  const checked = checkedJavascript({
    tsconfigFile: path.join(root, layout.typescriptProject ?? 'tsconfig.json'),
    projectRoot: root,
    layout,
  });
  return { untypedJavascript: checked !== undefined, checkedJavascript: checked ?? [] };
}

/**
 * The values of the lint policy that the engine does not work out itself, by the names the policy gives them. One
 * that the project does not have is undefined.
 */
export async function policyValues(shipped: Shipped): Promise<object> {
  const { root, policy, layout, environment } = shipped;
  const security = securityFactsFor(root, layout);
  const values = {
    ...usedTestRunnerValues(shipped),
    ...reactValues(shipped),
    ...javascriptValues(shipped),
    validationLibrary: validationBehavior(policy.libraries).name,
    carried: (environment[CARRIED_VARIABLE] ?? '').split(','),
  };
  const { yamlMajor, nodeFetchTimeout, httpDefaults } = await security;
  return { ...values, yamlMajor, nodeFetchTimeout, httpDefaults };
}
