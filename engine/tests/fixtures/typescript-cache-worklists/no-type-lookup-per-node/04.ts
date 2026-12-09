import ts from 'typescript';
const wanted = new Set();
const calls = new Map();
function visit(node) { const symbol = checker.getSymbolAtLocation(node); if (node.kind === 1) return symbol; ts.forEachChild(node, visit); }