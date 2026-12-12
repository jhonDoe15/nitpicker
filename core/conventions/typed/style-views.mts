import { jscpdIgnoredNotices as untypedJscpdIgnoredNotices } from '../../../shared/conventions/tool-precedence.mts';
import {
  strykerIgnoredNotices as untypedStrykerIgnoredNotices,
  typescriptIgnoredNotices as untypedTypescriptIgnoredNotices,
} from '../../../languages/typescript/preset/project-configs/ignored-notices.mts';
import { testsIgnoredNotices as untypedTestsIgnoredNotices } from '../../../languages/typescript/preset/project-configs/test-runner/test-runner-notices.mts';
import { dependencyVersionNotices as untypedDependencyVersionNotices } from '../../../languages/typescript/preset/eslint-config/react/version-notices/version-notices.mts';
import type { NitpickerConfig } from '../../../shared/values/config-types.mts';
import type { StyleContext } from './convention-types.mts';

export type Notices = (context: StyleContext) => string[];

export const jscpdIgnoredNotices: (config: NitpickerConfig, projectRoot: string) => string[] =
  untypedJscpdIgnoredNotices;
export const strykerIgnoredNotices: Notices = untypedStrykerIgnoredNotices;
export const typescriptIgnoredNotices: Notices = untypedTypescriptIgnoredNotices;
export const testsIgnoredNotices: Notices = untypedTestsIgnoredNotices;
export const dependencyVersionNotices: Notices = untypedDependencyVersionNotices;
