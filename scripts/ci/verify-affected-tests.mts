import path from 'node:path';
import { createVitest } from 'vitest/node';
import { type Oracle, checkAgainstVitest } from './selector/audit.mts';
import { createModel } from './selector/model.mts';
import { tracked } from './selector/sampling.mts';

const root = path.resolve(import.meta.dirname, '../..');

async function openOracle(): Promise<Oracle> {
  const context = await createVitest('test', {
    config: path.join(root, 'vitest.config.mts'),
    watch: false,
    root,
  });
  return {
    related: async (changed) => {
      context.config.related = changed.map((file) => path.join(root, file));
      const specifications = await context.getRelevantTestSpecifications();
      return [...new Set(specifications.map(({ moduleId }) => path.relative(root, moduleId)))];
    },
    close: async () => {
      await context.close();
    },
  };
}

process.exitCode = await checkAgainstVitest({
  environment: process.env,
  loadModel: () => createModel(tracked(root, process.env), {}),
  openOracle,
  stdout: process.stdout,
  stderr: process.stderr,
});
