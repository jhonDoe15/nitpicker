import { findPackageJSON } from 'node:module';
function manifest() { return findPackageJSON('typescript', import.meta.url); }
export function names(files: string[]) { return files.flatMap((file) => [manifest(), file]); }