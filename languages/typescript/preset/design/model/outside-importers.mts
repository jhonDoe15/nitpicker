import path from 'node:path';
import { type ProgramRequest, projectProgramInputs } from '../../unused-api/program.mts';

/** The files of other workspace packages that import this one, by any path. */
export function outsideImporters(request: ProgramRequest): string[] {
  const inside = `${path.resolve(request.projectRoot)}${path.sep}`;
  return projectProgramInputs(request).rootNames.filter(
    (file) => !path.resolve(file).startsWith(inside),
  );
}
