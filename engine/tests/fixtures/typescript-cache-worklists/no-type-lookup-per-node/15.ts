import ts from 'typescript';
const wanted = new Set();
const calls = new Map();
function visit(node) { const symbol = checker.getSymbolAtLocation(node.name); record(symbol ?? fallback); ts.forEachChild(node, visit); }