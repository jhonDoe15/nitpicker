import ts from 'typescript';
const wanted = new Set();
const calls = new Map();
for (const node of nodes) { const symbol = checker.getSymbolAtLocation(node); if (!ts.isIdentifier(node)) continue; use(symbol); }