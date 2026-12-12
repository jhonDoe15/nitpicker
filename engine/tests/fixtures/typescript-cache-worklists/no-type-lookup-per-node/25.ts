import ts from 'typescript';
const wanted = new Set();
const calls = new Map();
export const rule = { create(context) { return { Identifier(node) { if (wanted.has(services.getSymbolAtLocation(node))) context.report({ node }); } }; } };