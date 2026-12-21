import { noticeStyle } from '../../../../core/conventions/typed/notice-style.mts';
import type { StyleFactory } from '../../../../core/conventions/typed/convention-types.mts';
import { eslintConfigStyle } from '../../preset/eslint-project/eslint-style.mts';
import { dependencyVersionNotices } from '../../preset/eslint-config/react/version-notices/version-notices.mts';
import {
  strykerIgnoredNotices,
  typescriptIgnoredNotices,
} from '../../preset/project-configs/ignored-notices.mts';
import { testsIgnoredNotices } from '../../preset/project-configs/test-runner/test-runner-notices.mts';
import { scriptProjectToolNotices } from '../../preset/project-tools/ignored-notices.mts';

const scriptStyle = noticeStyle((context) => [
  ...typescriptIgnoredNotices(context),
  ...strykerIgnoredNotices(context),
  ...testsIgnoredNotices(context),
  ...dependencyVersionNotices(context),
]);

export const SCRIPT_STYLES: readonly StyleFactory[] = [
  scriptStyle,
  eslintConfigStyle,
  noticeStyle(scriptProjectToolNotices),
];
