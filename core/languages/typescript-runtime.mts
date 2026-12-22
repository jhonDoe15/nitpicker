/**
 * The parts of the TypeScript preset that core calls for every preset (head policy, layout, snapshot
 * steps, init detection). They load with core, unlike the TypeScript entry, so they stay out of
 * the descriptors: their modules import core back.
 */
export * as typescriptRuntime from '../../languages/typescript/runtime.mts';
