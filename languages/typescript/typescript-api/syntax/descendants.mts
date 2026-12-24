import type TypeScript from 'typescript';

export function descendants(ts: typeof TypeScript, root: TypeScript.Node): TypeScript.Node[] {
  const nodes = [root];
  for (const node of nodes) {
    ts.forEachChild(node, (child) => {
      nodes.push(child);
    });
  }
  return nodes;
}
