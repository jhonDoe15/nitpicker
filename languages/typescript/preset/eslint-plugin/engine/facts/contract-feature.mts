import path from 'node:path';
import { layoutFeatures } from '../../../architecture/strict-layout.mts';
import { perLayout } from '../../../head-policy.mts';

const featureIndex: () => RegExp = perLayout(
  () => new RegExp(`${layoutFeatures().feature}/index\\.[cm]?[jt]sx?$`, 'u'),
);

export function featureOf(filename: string): string {
  return featureIndex().test(filename.replaceAll('\\', '/'))
    ? path.basename(path.dirname(filename))
    : '';
}
