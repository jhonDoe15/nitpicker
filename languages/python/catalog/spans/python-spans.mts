import { attempt } from '../../../../shared/values/attempt/attempt.mts';
import { fieldOf, listOf } from '../../../../shared/values/readers.mts';
import { pythonEngine } from '../../adapters/analysis/engine/python-engine.mts';

function spanOf(entry: unknown): unknown {
  return Object.fromEntries(
    ['file', 'name', 'start', 'end'].map((field) => [field, fieldOf(entry, field)]),
  );
}

export function pythonSpans(request: {
  readonly root: string;
  readonly files: readonly string[];
}): readonly unknown[] {
  const measured = attempt(() => pythonEngine({ projectRoot: request.root }, request.files));
  return measured.ok ? listOf(measured.value.functions).map((entry) => spanOf(entry)) : [];
}
