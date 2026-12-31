import { createRequire } from 'node:module';
import type TypeScript from 'typescript';
import { latestOnly } from '../../../../shared/values/caching/latest-only.mts';
import { once } from '../../../../shared/values/caching/memoized.mts';
import { selectTypeScriptApi } from '../../typescript-api/api-selection.mts';

const loadTypeScript: (file: string) => typeof TypeScript = createRequire(import.meta.url);

const selectedApi = once(() => selectTypeScriptApi().file);

type ParsedSource = { readonly ts: typeof TypeScript; readonly source: TypeScript.SourceFile };

type SourceInput = { readonly api: string; readonly file: string; readonly text: string };

const latestSource = latestOnly(
  ({ api, file, text }: SourceInput): ParsedSource => {
    const ts = loadTypeScript(api);
    return { ts, source: ts.createSourceFile(file, text, ts.ScriptTarget.Latest, true) };
  },
  (left, right) => left.api === right.api && left.file === right.file && left.text === right.text,
);

export function parsedSource(text: string, file: string): ParsedSource {
  return latestSource({ api: selectedApi(), file, text });
}

export function descendants(ts: typeof TypeScript, root: TypeScript.Node): TypeScript.Node[] {
  const nodes = [root];
  for (const node of nodes) {
    ts.forEachChild(node, (child) => {
      nodes.push(child);
    });
  }
  return nodes;
}
