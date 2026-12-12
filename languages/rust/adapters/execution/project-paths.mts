import path from 'node:path';
import { isStrictlyInside } from '../../../../shared/filesystem.mts';

/** The `/`-separated path of `absolute` inside `projectRoot`, or undefined outside it. */
export function projectRelative(projectRoot: string, absolute: string): string | undefined {
  return isStrictlyInside(projectRoot, absolute)
    ? path.relative(projectRoot, absolute).split(path.sep).join('/')
    : undefined;
}
