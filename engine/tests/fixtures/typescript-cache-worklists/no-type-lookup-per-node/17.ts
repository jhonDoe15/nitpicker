import ts from 'typescript';
const wanted = new Set();
const calls = new Map();
function visit(node) { if (wanted.has(checker.getSymbolAtLocation(node.name))) record(node); wanted.add(node); ts.forEachChild(node, visit); }