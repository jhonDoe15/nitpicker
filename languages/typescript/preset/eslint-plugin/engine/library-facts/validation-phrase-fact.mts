import type { Environment } from '../../../../../../shared/processes/environment.mts';
import { validationBehavior } from '../../../libraries/project-libraries.mts';
import { fileLibraries } from './project-libraries-fact.mts';

export function validationPhraseFact(
  filename: string,
  project: { readonly root: string; readonly environment: Environment },
): string {
  return validationBehavior(fileLibraries(filename, project)).phrase;
}
