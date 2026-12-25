import type { TSESTree } from '@typescript-eslint/utils';
export function read(fn: TSESTree.Fn, rows: Row[]) { return fn.params.map((file) => rows.filter((row) => row.id === file.id)); }
