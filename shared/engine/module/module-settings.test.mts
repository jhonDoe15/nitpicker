import path from 'node:path';
import { describe, expect, it } from 'vitest';
import { useTempProjects } from '../../test-support/temp-projects.mts';
import { buildWideArguments, buildWideOf } from './module-settings.mts';

const projectWith = useTempProjects('nitpicker-module-settings-');

describe('buildWideOf', () => {
  it('cannot make a family of a call that ends in --run with no file', () => {
    expect(buildWideOf(['--files', 'main.txt', '--run'])).toBeUndefined();
  });

  it('cannot make a family of a call whose --run file is not a JSON object', () => {
    const root = projectWith({
      'list.json': '[1]',
      'nothing.json': 'null',
      'number.json': '7',
      'broken.json': '{',
    });
    const refused = ['list.json', 'nothing.json', 'number.json', 'broken.json', 'missing.json'].map(
      (file) => buildWideOf(['--run', path.join(root, file)]),
    );
    expect(refused).toStrictEqual([undefined, undefined, undefined, undefined, undefined]);
  });

  it('leaves the XPath rules, the suppress marker and the custom rules root to the family', () => {
    expect(
      buildWideOf([
        ...['--xpath-rules', 'rules.json', '--suppress-marker', 'QUIET'],
        ...['--custom-rules-root', '/project', '--jdk', '/jdk'],
      ]),
    ).toStrictEqual([['--jdk', '/jdk']]);
  });

  it('takes a --run file that sets only the settings a request gives itself', () => {
    const root = projectWith({ 'own.json': '{"main-roots":"src","xpath-only":"a"}' });
    expect(buildWideOf(['--run', path.join(root, 'own.json'), '--jdk', '/jdk'])).toStrictEqual([
      ['--jdk', '/jdk'],
    ]);
  });
});

describe('buildWideArguments', () => {
  it('writes a setting with its value and one without it', () => {
    expect(
      buildWideArguments([
        ['--jdk', '/jdk'],
        ['--test-only', undefined],
      ]),
    ).toStrictEqual(['--jdk', '/jdk', '--test-only']);
  });
});
