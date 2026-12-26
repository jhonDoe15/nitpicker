import type { Linter } from 'eslint';
import { securitySupportGlobs } from '../policy/security-facts.mts';
import { type ScopeLayout, linterConfigs } from '../typed/config-types.mts';
import { readManifest } from '../typed/scope-views.mts';
import { productionScope } from '../scope-support.mts';
import { serverRuleIds } from './server-rules.mts';
import { nitpickerRules } from '../../eslint-plugin/index.mts';

const SERVER_FRAMEWORKS = [
  '@nestjs/core',
  'express',
  'fastify',
  'hono',
  'koa',
  '@hapi/hapi',
  'restify',
  '@adonisjs/core',
  '@feathersjs/feathers',
  '@apollo/server',
  'graphql-yoga',
  'elysia',
  'h3',
];

const BROWSER_APP_TOOLS = ['next', 'nuxt', 'vite'];
const COMPONENT_FILES = '**/*.{tsx,jsx}';
const BOOLEAN_CAST_RULE = 'nitpicker/no-uncoerced-request-input';

export function isServerProject(projectRoot: string): boolean {
  const manifest = readManifest(projectRoot);
  return [manifest?.dependencies, manifest?.peerDependencies].some((dependencies) =>
    SERVER_FRAMEWORKS.some((name) => Object.hasOwn(dependencies ?? {}, name)),
  );
}

export function usesBrowserAppTool(dependencyNames: readonly string[]): boolean {
  return BROWSER_APP_TOOLS.some((name) => dependencyNames.includes(name));
}

export function booleanCastScopeConfigFor(
  layout: ScopeLayout,
  { componentsOnly }: { componentsOnly: boolean },
): Linter.Config[] {
  const { files, ignores } = productionScope(layout);
  return linterConfigs([
    {
      files: componentsOnly ? files.map((glob) => [glob, COMPONENT_FILES]) : files,
      ignores: [...ignores, ...securitySupportGlobs()],
      plugins: { nitpicker: nitpickerRules },
      rules: { [BOOLEAN_CAST_RULE]: ['error', { castsOnly: true }] },
    },
  ]);
}

export function serverScopeConfigFor(
  layout: ScopeLayout,
  { browser }: { browser: boolean },
): Linter.Config[] {
  const { files, ignores } = productionScope(layout);
  return linterConfigs([
    {
      files,
      ignores: [...ignores, ...securitySupportGlobs(), ...(browser ? [COMPONENT_FILES] : [])],
      plugins: { nitpicker: nitpickerRules },
      rules: Object.fromEntries(serverRuleIds.map((id) => [id, 'error'])),
    },
  ]);
}
