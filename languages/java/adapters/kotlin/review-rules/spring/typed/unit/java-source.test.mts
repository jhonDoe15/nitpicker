import { expect, it } from 'vitest';
import { temporaryProjectMaker } from '../../../../../../../../core/test-support/temporary-roots.mts';
import { javaSourceReader } from '../java-source.mts';

const projectWith = temporaryProjectMaker('nitpicker-java-source-');

it('reads a Java class by the package it declares, wherever its file lies', () => {
  const placed = 'package demo;\n\ninterface Orders {}\n';
  const moved = 'package demo;\n\ninterface Items {}\n';
  const projectRoot = projectWith({
    'src/main/java/demo/Orders.java': placed,
    'src/main/java/tools/Items.java': moved,
    'src/main/java/Main.java': 'class Main {}\n',
  });
  const read = javaSourceReader({ projectRoot, javaRoots: ['src/main/java'] });

  expect(['demo.Orders', 'demo.Items', 'Main', 'demo.Gone'].map(read)).toEqual([
    placed,
    moved,
    'class Main {}\n',
    undefined,
  ]);
});
