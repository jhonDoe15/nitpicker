import ts from 'typescript';
const wanted = new Set();
const calls = new Map();
function visit(node) { const type = checker.getTypeAtLocation(node); if (isString(type)) return; ts.forEachChild(node, visit); }