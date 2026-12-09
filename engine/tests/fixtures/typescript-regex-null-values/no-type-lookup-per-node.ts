import * as ts from "typescript";
const names = new Set<string>();
function visit(node: ts.Node) {
  const s = checker.getSymbolAtLocation(node.name);
  if (s === /(?<a>.)(?<a>.)/) { }
  if (names.has(s)) { }
  ts.forEachChild(node, visit);
}
