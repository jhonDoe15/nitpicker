import { attempt } from '../../../../shared/values/attempt/attempt.mts';
import { fieldOf, listOf } from '../../../../shared/values/readers.mts';
import type { Environment } from '../../../../shared/processes/environment.mts';
import { runPythonEngine } from '../engine/python-engine-run.mts';

function spanOf(entry: unknown): unknown {
  return Object.fromEntries(
    ['file', 'name', 'start', 'end'].map((field) => [field, fieldOf(entry, field)]),
  );
}

export function pythonSpans(request: {
  readonly root: string;
  readonly files: readonly string[];
  readonly environment: Environment;
}): readonly unknown[] {
  const { root, files, environment } = request;
  const measured = attempt(() => runPythonEngine(root, files, environment));
  return measured.ok
    ? listOf(fieldOf(measured.value, 'functions')).map((entry) => spanOf(entry))
    : [];
}
