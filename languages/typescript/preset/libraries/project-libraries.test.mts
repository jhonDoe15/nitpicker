import { tmpdir } from 'node:os';
import path from 'node:path';
import { describe, expect, it } from 'vitest';
import { fieldOf, fieldsOf } from '../../../../shared/values/readers.mts';
import {
  nestedCheckout,
  useGitCheckouts,
} from '../../../../core/diff/git/test-support/git-checkout.mts';
import { resolveHeadPolicy, withHeadCheckoutFacts } from '../head-policy.mts';
import { detectLibraries, validationBehavior } from './project-libraries.mts';
import { useTemporaryProjects } from '../test-support/temporary-projects.mts';

const { gitCheckout } = useGitCheckouts();

const { projectWith: filesIn } = useTemporaryProjects('nitpicker-libraries-');

function projectWith(manifests: Record<string, unknown>) {
  return filesIn(
    Object.fromEntries(
      Object.entries(manifests).map(([directory, manifest]) => [
        path.join(directory, 'package.json'),
        JSON.stringify(manifest),
      ]),
    ),
  );
}

describe('library detection', () => {
  it('reads validation and logger libraries from the manifest, dependencies first', () => {
    const root = projectWith({
      '.': {
        dependencies: { valibot: '1.0.0', winston: '3.0.0' },
        devDependencies: { zod: '4.0.0', pino: '9.0.0', yup: '1.0.0' },
      },
    });

    expect(detectLibraries(root)).toEqual({
      validation: ['valibot', 'zod', 'yup'],
      logger: ['winston', 'pino'],
      packages: {
        '.': {
          production: { validation: ['valibot'], logger: ['winston'] },
          development: { validation: ['zod', 'yup'], logger: ['pino'] },
        },
      },
    });
  });

  it('finds nothing in a project without a manifest', () => {
    expect(detectLibraries(path.join(tmpdir(), 'nitpicker-no-such-project'))).toEqual({
      validation: [],
      logger: [],
      packages: {},
    });
  });

  it('puts the detected libraries into the head policy of a TypeScript project', () => {
    const root = projectWith({ '.': { dependencies: { joi: '17.0.0', pino: '9.0.0' } } });

    expect(resolveHeadPolicy({}, root).libraries).toEqual({
      validation: ['joi'],
      logger: ['pino'],
      packages: {
        '.': {
          production: { validation: ['joi'], logger: ['pino'] },
          development: { validation: [], logger: [] },
        },
      },
    });
  });

  it('skips manifests in git-ignored folders and nested checkouts of a Git project', () => {
    const manifest = JSON.stringify({ dependencies: { zod: '4.0.0' } });
    const root = gitCheckout(
      {
        'package.json': JSON.stringify({ dependencies: { valibot: '1.0.0' } }),
        'packages/api/package.json': manifest,
        'scratch/app/package.json': manifest,
        ...nestedCheckout('agent', { 'packages/web/package.json': manifest }),
      },
      ['scratch/'],
    );

    expect(Object.keys(detectLibraries(root).packages)).toEqual(['.', 'packages/api']);
  });
});

describe('libraries of the base run', () => {
  it('takes the libraries of every package from the head checkout', () => {
    const root = projectWith({
      '.': { dependencies: { joi: '17.0.0' } },
      'packages/api': { dependencies: { valibot: '1.0.0' } },
    });
    const head = resolveHeadPolicy({}, root);
    const base = withHeadCheckoutFacts({ libraries: { validation: [], logger: [] } }, head);

    expect(base.libraries).toEqual(head.libraries);
    expect(Object.keys(fieldsOf(fieldOf(base.libraries, 'packages')))).toEqual([
      '.',
      'packages/api',
    ]);
  });

  it('takes the colocated test placement of a checkout without test roots', () => {
    const head = resolveHeadPolicy({}, projectWith({ '.': {} }));
    const base = withHeadCheckoutFacts({ layout: { sourceRoots: ['lib'] } }, head);

    expect(base.layout).toEqual({ sourceRoots: ['lib'], colocatedTests: true });
    expect(withHeadCheckoutFacts({ layout: {} }, { layout: {} }).layout).toEqual({});
  });
});

describe('libraries of the packages of a project', () => {
  const monorepo = {
    '.': { dependencies: { joi: '17.0.0' } },
    'packages/api': { dependencies: { valibot: '1.0.0' }, devDependencies: { yup: '1.0.0' } },
    'packages/api/src': {},
    'packages/node_modules/dep': { dependencies: { arktype: '2.0.0' } },
    'dist/lib': { dependencies: { zod: '4.0.0' } },
  };

  it('records every package directory that declares libraries, except dependencies and excluded folders', () => {
    const root = projectWith(monorepo);

    expect(
      Object.keys(detectLibraries(root, (file: string) => file.startsWith('dist/')).packages),
    ).toEqual(['.', 'packages/api']);
  });
});

describe('validation behavior', () => {
  it('falls back to zod when no validation library is detected', () => {
    expect(validationBehavior(undefined).name).toBe('zod');
    expect(validationBehavior({ validation: [] }).name).toBe('zod');
  });

  it('names the first detected library and accepts all of them', () => {
    const behavior = validationBehavior({ validation: ['yup', 'zod'] });

    expect([behavior.name, behavior.accepted.map(({ id }) => id)]).toEqual(['yup', ['yup', 'zod']]);
  });
});
