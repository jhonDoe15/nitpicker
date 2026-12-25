import type { TSESTree } from '@typescript-eslint/utils';
export function read(fn: TSESTree.Block, rows: Row[]) { return fn.body.map((file) => rows.filter((row) => row.id === file.id)); }
