import ts from 'typescript';
const wanted = new Set();
const calls = new Map();
export const rule = { create(context) { return { ClassDeclaration(node) { const symbol = services.getSymbolAtLocation(node); if (!node.id) return; } }; } };