import { second } from './shared/extra';
export const tagged = (second as any)`a`;
export const held = { second };
export const listed = [second];
export const typed: typeof second = second;
export const spread = [...[second]];
