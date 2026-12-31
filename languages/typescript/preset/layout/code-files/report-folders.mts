import path from 'node:path';
import { isFile } from '../../../../../shared/filesystem.mts';
import { relativePath } from '../../../../../shared/paths/contained-path.mts';

const REPORT_FOLDER = path.join('reports', 'quality');
const MANIFEST = 'package.json';

export function isPackageReportFolder(absolute: string): boolean {
  const owner = path.dirname(path.dirname(absolute));
  return (
    relativePath(owner, absolute) === REPORT_FOLDER &&
    isFile(path.join(owner, MANIFEST)) &&
    !isFile(path.join(absolute, MANIFEST))
  );
}
