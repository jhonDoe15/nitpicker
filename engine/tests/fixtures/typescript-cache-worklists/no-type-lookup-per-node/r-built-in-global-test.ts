import * as ts from "typescript";
function visit(node: ts.Node) { const s = checker.getSymbolAtLocation(node); if (node.kind === Symbol.iterator) return; use(s); ts.forEachChild(node, visit); }
