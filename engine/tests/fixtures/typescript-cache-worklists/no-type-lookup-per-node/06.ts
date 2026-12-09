import ts from 'typescript';
const wanted = new Set();
const calls = new Map();
function visit(node) { const symbol = checker.getSymbolAtLocation(node); record(symbol); if (!node.name) return; ts.forEachChild(node, visit); }