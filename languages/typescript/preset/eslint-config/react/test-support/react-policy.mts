import type { Linter } from 'eslint';
import { type PolicyProject, policyPart } from '../../../test-support/policy-part.mts';

const REACT_PROJECT: PolicyProject = { manifest: { dependencies: { react: '19.0.0' } } };

/** What the lint policy adds for a React project: production code, tests, stories, typed rules, then globals. */
export async function reactPolicy(project: PolicyProject = {}): Promise<Linter.Config[]> {
  const parts = ['react', 'react-typed', 'react-globals'];
  return policyPart(parts, { ...REACT_PROJECT, ...project });
}

/** The part of it that needs no types. */
export async function reactSyntaxPolicy(project: PolicyProject = {}): Promise<Linter.Config[]> {
  return policyPart(['react'], { ...REACT_PROJECT, ...project });
}

export const reactSyntaxConfig = await reactSyntaxPolicy();
