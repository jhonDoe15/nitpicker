import {
  engineStepOutput,
  isListable,
  type Environment,
  type ListedFile,
} from '../../../../../shared/engine/engine-files.mts';
import { javascriptOracle } from '../../../../../shared/engine/notices/javascript-oracle.mts';
import type { UNANSWERED } from '../../../../../shared/engine/notices/notice-scope.mts';

const STRUCTURE_STEP = {
  step: 'typescript-structure',
  tool: 'structure',
  label: 'the JavaScript structure analyzer',
  unchecked: 'The structure metrics and the reuse checks',
};

export function structureOutput<Result>(
  command: string,
  {
    files,
    environment,
    flags,
  }: {
    readonly files: readonly ListedFile[];
    readonly environment: Environment;
    readonly flags?: readonly string[];
  },
  read: (out: string, listed: readonly ListedFile[]) => Result,
): Result | typeof UNANSWERED | undefined {
  if (javascriptOracle()) {
    return undefined;
  }
  const listed = files.filter((file) => isListable(file));
  return engineStepOutput(
    command,
    { files: listed, environment, flags, step: STRUCTURE_STEP },
    (out) => read(out, listed),
  );
}
