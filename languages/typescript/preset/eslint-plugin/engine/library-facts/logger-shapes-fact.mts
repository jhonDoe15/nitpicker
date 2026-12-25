import type { Environment } from '../../../../../../shared/processes/environment.mts';
import { loggerShapes } from '../../../libraries/project-libraries.mts';
import { fileLibraries } from './project-libraries-fact.mts';

export function loggerShapesFact(
  filename: string,
  project: { readonly root: string; readonly environment: Environment },
): string {
  return loggerShapes(fileLibraries(filename, project)).join(',');
}
