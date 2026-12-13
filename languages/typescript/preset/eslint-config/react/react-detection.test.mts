import { afterEach, describe, expect, it } from 'vitest';
import { analyzedProjectRoot, isReactProject } from './react-scope.mts';
import { reactMajorOf } from '../scope-support.mts';
import { manifestWith, temporaryProjects } from './test-support/react-projects.mts';

const { projectWith, removeProjects } = temporaryProjects();

afterEach(removeProjects);

describe('React detection', () => {
  it.each([
    ['dependencies', { dependencies: { react: '19.0.0' } }],
    ['devDependencies', { devDependencies: { react: '19.0.0' } }],
    ['both', { dependencies: { react: '19.0.0' }, devDependencies: { react: '19.0.0' } }],
    ['peerDependencies, as in a component library', { peerDependencies: { react: '^18 || ^19' } }],
    ['optionalDependencies', { optionalDependencies: { react: '19.0.0' } }],
  ])('turns on when react is in %s', (_name, fields) => {
    const projectRoot = projectWith(manifestWith(fields));

    expect(isReactProject({ projectRoot })).toBe(true);
  });

  it.each([
    ['no manifest', undefined],
    ['a manifest without dependencies', manifestWith({})],
    ['other dependencies only', manifestWith({ dependencies: { preact: '10.0.0' } })],
    [
      'react only as an optional peer dependency',
      manifestWith({
        peerDependencies: { react: '>=18' },
        peerDependenciesMeta: { react: { optional: true } },
      }),
    ],
    ['react-dom without react', manifestWith({ dependencies: { 'react-dom': '19.0.0' } })],
    ['a malformed manifest', '{ not json'],
    ['a manifest that is JSON null', 'null'],
    ['a manifest that is a JSON number', '5'],
  ])('stays off with %s', (_name, manifest) => {
    const projectRoot = projectWith(manifest);

    expect(isReactProject({ projectRoot })).toBe(false);
  });

  it('lets the config switch the scope on or off whatever package.json says', () => {
    const withReact = projectWith(manifestWith({ dependencies: { react: '19.0.0' } }));
    const withoutReact = projectWith(manifestWith({}));

    expect(isReactProject({ projectRoot: withReact, react: { enabled: false } })).toBe(false);
    expect(isReactProject({ projectRoot: withoutReact, react: { enabled: true } })).toBe(true);
    expect(isReactProject({ projectRoot: withReact, react: { styling: 'css-in-js' } })).toBe(true);
    expect(isReactProject({ projectRoot: withoutReact, react: {} })).toBe(false);
  });

  it('reads the analyzed project from the ESLint wrapper environment, else the working directory', () => {
    expect(analyzedProjectRoot({ NITPICKER_DIFF_ESLINT_PROJECT_ROOT: '/analyzed' })).toBe(
      '/analyzed',
    );
    expect(analyzedProjectRoot({})).toBe(process.cwd());
  });

  it('targets the lowest React major a published library supports, and what an app installs', () => {
    const library = projectWith(
      manifestWith({ peerDependencies: { react: '^17.0.0 || ^18.0.0 || ^19.0.0' } }),
    );
    const privateApp = projectWith(
      JSON.stringify({
        private: true,
        peerDependencies: { react: '^17 || ^19' },
        devDependencies: { react: '19.1.0' },
      }),
    );

    expect(reactMajorOf(library)).toBe(17);
    expect(reactMajorOf(privateApp)).toBe(19);
  });
});
