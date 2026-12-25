import { fileURLToPath } from 'node:url';
import type { SpanReader } from '../../../../shared/engine/spans/function-spans.mts';
import { runTreeProcess } from '../../../../shared/near-duplicates/tree-sitter/tree-process.mts';
import { checkoutModuleUrl } from '../../../../shared/paths/checkout-module.mts';
import { listOf } from '../../../../shared/values/readers.mts';

const SPANS_PROCESS = fileURLToPath(
  checkoutModuleUrl(new URL('tree-spans-process.mjs', import.meta.url)),
);

export function treeSpans(grammar: 'go' | 'kotlin'): SpanReader {
  return ({ root, files }) =>
    listOf(
      runTreeProcess({
        script: SPANS_PROCESS,
        request: { root, files, grammar },
        subject: grammar,
      }),
    );
}
