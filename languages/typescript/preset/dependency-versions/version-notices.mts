import { fieldsOf } from '../../../../shared/values/readers.mts';
import { isReactProject } from '../eslint-config/scope-support.mts';
import { detectedVersion } from './detected-version.mts';

export function dependencyVersionNotices({
  config,
  projectRoot,
}: {
  readonly config: { readonly react?: unknown };
  readonly projectRoot: string;
}): string[] {
  if (!isReactProject({ projectRoot, react: fieldsOf(config.react) })) {
    return [];
  }
  const react = detectedVersion(projectRoot, 'react');
  return react === undefined ? [] : [`Detected react ${react.version} (${react.source})`];
}
