import ts from 'typescript';
const wanted = new Set();
const calls = new Map();
function visit(node) { const symbol = checker.getSymbolAtLocation(node); if (!symbol) return; ts.forEachChild(node, visit); }