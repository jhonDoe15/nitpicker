import ts from 'typescript';
const wanted = new Set();
const calls = new Map();
function visit(node) { const symbol = checker.getSymbolAtLocation(node); const name = node.getText(); if (!names.has(name)) return; ts.forEachChild(node, visit); }