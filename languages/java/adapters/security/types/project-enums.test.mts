import { describe, expect, it } from 'vitest';
import { useTempProjects } from '../../../../../shared/test-support/temp-projects.mts';
import { projectEnums } from './project-enums.mts';

const projectWith = useTempProjects('nitpicker-project-enums-');

describe('projectEnums', () => {
  it('names a type that the sources declare as an enum only, and skips a source root that is absent', () => {
    const root = projectWith({
      'src/main/java/lab/Mode.java': 'enum Mode { FAST }\nenum Shared { ONE }\n',
      'src/main/java/lab/Shared.java': 'class Shared {}\n',
    });
    const isEnum = projectEnums(root, ['src/generated/java', 'src/main/java']);

    expect(['Mode', 'Shared', 'Other'].map((name) => isEnum(name))).toEqual([true, false, false]);
  });
});
