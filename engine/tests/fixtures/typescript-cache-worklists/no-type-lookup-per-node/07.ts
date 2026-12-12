import ts from 'typescript';
const wanted = new Set();
const calls = new Map();
export const rule = { create(context) { return { Identifier(node) { const symbol = services.getSymbolAtLocation(node); if (symbol && wanted.has(symbol)) report(node, symbol.name); } }; } };