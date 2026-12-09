import ts from 'typescript';
const wanted = new Set();
const calls = new Map();
function visit(node) { let i = 0; while (i++ < 3) { const symbol = checker.getSymbolAtLocation(node); if (!node.name) continue; use(symbol); } ts.forEachChild(node, visit); }