import { sep } from 'node:path';
function slashed(value: string): string { return value.split(sep).join("/"); }
export const use = () => slashed('a');
