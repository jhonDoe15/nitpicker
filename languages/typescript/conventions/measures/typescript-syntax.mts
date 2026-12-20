import { createRequire } from 'node:module';
import type TypeScript from 'typescript';
import { selectTypeScriptApi } from '../../typescript-api/api-selection.mts';

const loadTypeScript: (file: string) => typeof TypeScript = createRequire(import.meta.url);

type ParsedSource = { readonly ts: typeof TypeScript; readonly source: TypeScript.SourceFile };

type LastSource = {
  readonly api: string;
  readonly file: string;
  readonly text: string;
  readonly parsed: ParsedSource;
};

const last: { source: LastSource | undefined } = { source: undefined };

export function parsedSource(text: string, file: string): ParsedSource {
  const api = selectTypeScriptApi().file;
  const known = last.source;
  if (known?.api === api && known.file === file && known.text === text) {
    return known.parsed;
  }
  const ts = loadTypeScript(api);
  const parsed = { ts, source: ts.createSourceFile(file, text, ts.ScriptTarget.Latest, true) };
  last.source = { api, file, text, parsed };
  return parsed;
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
