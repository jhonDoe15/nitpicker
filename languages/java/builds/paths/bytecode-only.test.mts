import { describe, expect, it } from 'vitest';
import { useTempProjects } from '../../../../shared/test-support/temp-projects.mts';
import { bytecodeOnlyNotes } from './bytecode-only.mts';

const projectWith = useTempProjects('nitpicker-bytecode-only-');

describe('bytecodeOnlyNotes', () => {
  it('counts the Groovy and Scala sources of the modules the run read', () => {
    const root = projectWith({
      'src/main/groovy/demo/Entry.groovy': '',
      'src/test/groovy/demo/EntrySpec.groovy': '',
      'src/main/java/demo/App.java': '',
      'src/main/resources/templates/Page.groovy': '',
      'app/src/main/scala/demo/Rates.scala': '',
      'src/test/java/fixtures/Sample.groovy': '',
      'buildSrc/src/main/groovy/conventions.groovy': '',
      'left-out/src/main/groovy/demo/Plugin.groovy': '',
      'vars/deploy.groovy': '',
      'Jenkinsfile.groovy': '',
    });

    expect(
      bytecodeOnlyNotes(root, ['', 'app']).map(({ tool, message }) => [
        tool,
        message.split(' (')[0],
      ]),
    ).toEqual([
      ['java', '2 Groovy source files were checked only as compiled classes'],
      ['java', '1 Scala source file was checked only as compiled classes'],
    ]);
  });

  it('says nothing about modules the run left out or a project without such sources', () => {
    const root = projectWith({
      'app/src/main/java/demo/App.java': '',
      'plugin/src/main/groovy/demo/Entry.groovy': '',
    });

    expect(bytecodeOnlyNotes(root, ['app'])).toEqual([]);
    expect(bytecodeOnlyNotes(root, ['./plugin'])).toHaveLength(1);
  });
});
