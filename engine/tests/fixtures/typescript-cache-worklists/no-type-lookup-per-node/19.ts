import ts from 'typescript';
const wanted = new Set();
const calls = new Map();
function visit(node) { let symbol = checker.getSymbolAtLocation(node); if (!node.name) return; ts.forEachChild(node, visit); }