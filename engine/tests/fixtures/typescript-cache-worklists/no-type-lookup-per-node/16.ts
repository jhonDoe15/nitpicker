import ts from 'typescript';
const wanted = new Set();
const calls = new Map();
export const rule = { create(context) { const targets = new Map(); return {
      VariableDeclarator(node) { targets.set(services.getSymbolAtLocation(node.id), node.id.name); },
      Identifier(node) {
        const symbol = services.getSymbolAtLocation(node);
        if (symbol && targets.has(symbol)) report(node);
      },
    }; } };