import ts from 'typescript';
const wanted = new Set();
const calls = new Map();
export const rule = { create(context) { return { Identifier(node) { const local = new Set(); if (local.has(services.getSymbolAtLocation(node))) report(node); } }; } };