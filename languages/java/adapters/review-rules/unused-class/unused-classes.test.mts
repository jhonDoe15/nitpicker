import { describe, expect, it } from 'vitest';
import { useTempProjects } from '../../../../../shared/test-support/temp-projects.mts';
import { module, summary, type Pair } from '../test-support/test-only-modules.mts';
import { readCompleteProjects } from '../test-only/test-only-classes.mts';
import { wholeBuild } from '../whole-build/whole-build.mts';
import { readUnusedClassFindings } from './unused-classes.mts';

const projectWith = useTempProjects('nitpicker-unused-class-');
const MAIN = 'src/main/java/shop';
const APP = `package shop;

class App {
  public static void main(String[] args) {}
}
`;
const FOUND = [`${MAIN}/price/Rounding.java:3 class:shop.price.Rounding`];

type Shop = {
  readonly rounding?: string;
  readonly app?: string;
  readonly files?: Readonly<Record<string, string>>;
  readonly main?: readonly Pair[];
  readonly tests?: readonly Pair[];
  readonly traits?: readonly 'published'[];
  readonly unseen?: boolean;
};

function rounding(header: string, before = ''): string {
  return `package shop.price;\n${before}\n${header} {\n}\n`;
}

function reported(shop: Shop = {}): string[] {
  const root = projectWith({
    [`${MAIN}/App.java`]: shop.app ?? APP,
    [`${MAIN}/price/Rounding.java`]: shop.rounding ?? rounding('public class Rounding'),
    ...shop.files,
  });
  const projects = [
    module(root, '', {
      classes: ['shop.App', 'shop.price.Rounding'],
      main: shop.main ?? [],
      tests: shop.tests ?? [],
      traits: shop.traits ?? [],
    }),
  ];
  return summary(
    readUnusedClassFindings(wholeBuild(root, readCompleteProjects(projects)), {
      projects,
      unseenModules: shop.unseen === true,
    }),
  );
}

describe('unused classes', () => {
  it('reports a class of an application that nothing uses', () => {
    expect(reported()).toEqual(FOUND);
  });

  it('is silent when main or test code uses the class', () => {
    expect(reported({ main: [['shop.App', 'shop.price.Rounding']] })).toEqual([]);
    expect(reported({ tests: [['shop.AppTest', 'shop.price.Rounding']] })).toEqual([]);
  });

  it('still reports a class that only uses itself', () => {
    expect(reported({ main: [['shop.price.Rounding$Mode', 'shop.price.Rounding']] })).toEqual(
      FOUND,
    );
  });

  it('is silent when a module of the build was not analysed', () => {
    expect(reported({ unseen: true })).toEqual([]);
  });

  it('is silent without an application', () => {
    expect(reported({ app: 'package shop;\n\nclass App {}\n' })).toEqual([]);
  });

  it('reports what is not public of a published module, and no class with a main method', () => {
    expect(reported({ traits: ['published'] })).toEqual([]);
    expect(reported({ traits: ['published'], rounding: rounding('class Rounding') })).toEqual(
      FOUND,
    );
    expect(
      reported({
        rounding: 'package shop.price;\nclass Rounding { static void main(String[] a) {} }\n',
      }),
    ).toEqual([]);
  });

  it.each([
    [
      'its qualified name in a resource',
      'src/main/resources/app.xml',
      '<bean class="shop.price.Rounding"/>',
    ],
    ['its simple name in a resource', 'src/main/resources/aliases.yml', 'type: Rounding'],
    [
      'its simple name in a string',
      `${MAIN}/Names.java`,
      'package shop; class Names { String s = "shop.x.Rounding"; }',
    ],
    [
      'a prefix of its name in a string',
      `${MAIN}/Names.java`,
      'package shop; class Names { String s = "shop." + kind; }',
    ],
    [
      'an import, for a constant that javac inlines',
      `${MAIN}/Names.java`,
      'package shop; import shop.price.Rounding; class Names {}',
    ],
    [
      'code of its package',
      `${MAIN}/price/Prices.java`,
      'package shop.price;\nclass Prices { int up = Rounding.UP; }',
    ],
    [
      'a Groovy specification',
      'src/it/groovy/RoundingSpec.groovy',
      'import shop.price.Rounding\nclass RoundingSpec {}',
    ],
    [
      'a file outside the usual folders',
      'deploy/job.yaml',
      'run: java -cp app.jar shop.price.Rounding',
    ],
    ['its simple name in a script', 'deploy/run.sh', 'java -cp app.jar "$PACKAGE.Rounding"'],
    ['a list of classes', 'src/main/resources/plugins.txt', 'shop.price.Rounding'],
    ['a folder that only looks like build output', 'config/build/jobs.yaml', 'type: Rounding'],
    [
      'a Scala source',
      'src/main/scala/Prices.scala',
      'import shop.price.{Rounding => Up}\nobject Prices',
    ],
    [
      'a string with its package',
      `${MAIN}/Names.java`,
      'package shop; class Names { String s = "shop.price"; }',
    ],
    [
      'a scan of a package above it',
      `${MAIN}/Names.java`,
      'package shop; class Names { Object o = ClassPath.from(l).getTopLevelClassesRecursive("shop"); }',
    ],
    [
      'a component scan with its own filter',
      `${MAIN}/Names.java`,
      'package shop; @ComponentScan(includeFilters = @Filter(classes = Sink.class)) class Names {}',
    ],
    [
      'a component scan with its own filter in XML',
      'src/main/resources/app.xml',
      '<context:include-filter type="assignable" expression="shop.Sink"/>',
    ],
    [
      'a search of class files',
      `${MAIN}/Names.java`,
      'package shop; class Names { String s = "classpath*:shop/**/*.class"; }',
    ],
    [
      'a scan of every bean',
      'src/main/resources/META-INF/beans.xml',
      '<beans bean-discovery-mode="all"/>',
    ],
  ])('is silent because of %s', (_name, file, text) => {
    expect(reported({ files: { [file]: text } })).toEqual([]);
  });

  it.each([
    [
      'a comment',
      `${MAIN}/Names.java`,
      'package shop;\n/** See shop.price.Rounding. */\nclass Names {}',
    ],
    [
      'a prefix that only selects packages',
      `${MAIN}/Names.java`,
      'package shop; class Names { boolean own(String s) { return s.startsWith("shop."); } }',
    ],
    [
      'a component scan that only filters by annotation',
      `${MAIN}/Names.java`,
      'package shop; class Names { { scanner.addIncludeFilter(new AnnotationTypeFilter(Job.class)); } }',
    ],
    ['a document', 'docs/prices.md', 'shop.price.Rounding rounds.'],
    [
      'a class of the same name elsewhere',
      `${MAIN}/tax/Taxes.java`,
      'package shop.tax; class Taxes { Rounding r; }',
    ],
    [
      'a baseline of nitpicker',
      'nitpicker-baseline.json',
      '{"identity":"class:shop.price.Rounding"}',
    ],
    [
      'a scan of annotated beans',
      'src/main/resources/META-INF/beans.xml',
      '<beans bean-discovery-mode="annotated"/>',
    ],
  ])('still reports a class next to %s', (_name, file, text) => {
    expect(reported({ files: { [file]: text } })).toEqual(FOUND);
  });

  it.each([
    [
      'a resource bundle, found by its name',
      rounding('class Rounding extends ListResourceBundle', 'import java.util.ListResourceBundle;'),
    ],
    [
      'a property editor, found by its name',
      rounding(
        'class Rounding extends PropertyEditorSupport',
        'import java.beans.PropertyEditorSupport;',
      ),
    ],
    ['a library type', rounding('public class Rounding extends Filter', 'import web.Filter;')],
    ['an unknown annotation', rounding('@Job public class Rounding', 'import jobs.Job;')],
    [
      'an annotation that may come from a wildcard',
      rounding('@Job public class Rounding', 'import jobs.*;'),
    ],
    [
      'an unknown annotation next to a Lombok wildcard',
      rounding('@Data @Job public class Rounding', 'import lombok.*;\nimport jobs.*;'),
    ],
  ])('is silent for a class with %s', (_name, text) => {
    expect(reported({ rounding: text })).toEqual([]);
  });

  it.each([
    ['Lombok annotations', rounding('@Data public class Rounding', 'import lombok.Data;')],
    ['a Lombok wildcard', rounding('@Data public class Rounding', 'import lombok.*;')],
    ['a qualified Lombok annotation', rounding('@lombok.Data public class Rounding')],
    [
      'an imported JDK supertype',
      rounding(
        'public class Rounding implements ThreadFactory',
        'import java.util.concurrent.ThreadFactory;',
      ),
    ],
    [
      'a servlet supertype, which only a name, an annotation or code registers',
      rounding(
        'public class Rounding extends HttpServlet',
        'import jakarta.servlet.http.HttpServlet;',
      ),
    ],
    ['a JDK supertype', rounding('public class Rounding extends RuntimeException')],
    ['an unused annotation type', rounding('public @interface Rounding')],
  ])('reports a class with %s', (_name, text) => {
    expect(reported({ rounding: text })).toEqual(FOUND);
  });
});

it('lists the classes by file and line, also those of the default package', () => {
  const root = projectWith({
    [`${MAIN}/App.java`]: APP,
    'src/main/java/Old.java': 'class Old {\n}\nclass Older {\n}\n',
    'src/main/java/Early.java': 'class Early {\n}\n',
  });
  const projects = [module(root, '', { classes: ['shop.App', 'Older', 'Old', 'Early'] })];

  expect(
    summary(
      readUnusedClassFindings(wholeBuild(root, readCompleteProjects(projects)), {
        projects,
        unseenModules: false,
      }),
    ),
  ).toEqual([
    'src/main/java/Early.java:1 class:Early',
    'src/main/java/Old.java:1 class:Old',
    'src/main/java/Old.java:3 class:Older',
  ]);
});

it('reports a class that only a build report names', () => {
  expect(
    reported({ files: { 'pom.xml': '<project/>', 'target/classes.xml': 'shop.price.Rounding' } }),
  ).toEqual(FOUND);
});

describe('unused classes that share a file', () => {
  function sharing(use: string): string[] {
    return reported({
      rounding: `package shop.price;\n\nclass Rounding {\n  static final int UP = 1;\n  static final Rounding ONE = null;\n}\n${use}\n`,
    });
  }

  it('are used when another type of the file names them, in code that leaves no trace', () => {
    expect(sharing('class Prices { int of(int k) { switch (k) { case Rounding.UP: } } }')).toEqual(
      [],
    );
    expect(sharing('@Deprecated(since = Rounding.UP)\nclass Prices {}')).toEqual([]);
  });

  it('are reported when only they name themselves', () => {
    expect(sharing('class Prices {}')).toEqual([
      `${MAIN}/price/Rounding.java:3 class:shop.price.Rounding`,
    ]);
  });
});

describe('unused classes of a build with Spring Data', () => {
  const SPRING_DATA = 'package shop;\nimport org.springframework.data.repository.Repository;\n';

  it.each([
    ['a fragment', 'interface Rounding$Base {}', 'RoundingCustom', 'RoundingCustomImpl'],
    ['a repository', 'interface Rounds extends Repository<A, B> {}', 'Other', 'RoundsImpl'],
  ])('is silent for the implementation of %s', (_name, repository, supertype, name) => {
    const implementation = `package shop.price;\n\nclass ${name} implements ${supertype} {}\n`;
    function found(orders: string): string[] {
      const root = projectWith({
        [`${MAIN}/App.java`]: APP,
        [`${MAIN}/Orders.java`]: `${orders}${repository}\n`,
        [`${MAIN}/Other.java`]: 'package shop;\ninterface Other {}\n',
        [`${MAIN}/RoundingCustom.java`]: 'package shop;\ninterface RoundingCustom {}\n',
        [`${MAIN}/price/${name}.java`]: implementation,
      });
      const projects = [module(root, '', { classes: ['shop.App', `shop.price.${name}`] })];
      return summary(
        readUnusedClassFindings(wholeBuild(root, readCompleteProjects(projects)), {
          projects,
          unseenModules: false,
        }),
      );
    }

    expect(found(SPRING_DATA)).toEqual([]);
    expect(found('package shop;\n')).toEqual([
      `${MAIN}/price/${name}.java:3 class:shop.price.${name}`,
    ]);
  });
});

describe('unused classes that a build may load by a computed name', () => {
  const LOADER = {
    [`${MAIN}/Sinks.java`]:
      'package shop;\nclass Sinks { Object load(String n) throws Exception { return Class.forName(n); } }\n',
    [`${MAIN}/price/Sink.java`]: 'package shop.price;\ninterface Sink {}\n',
    [`${MAIN}/price/SinkException.java`]:
      'package shop.price;\nclass SinkException extends Exception {}\n',
  };

  it('is silent for an implementation of a type of the build', () => {
    const text = rounding('public class Rounding implements Sink');

    expect(reported({ rounding: text, files: LOADER })).toEqual([]);
    expect(
      reported({
        rounding: text,
        files: { ...LOADER, [`${MAIN}/Sinks.java`]: 'package shop;\nclass Sinks {}\n' },
      }),
    ).toEqual(FOUND);
  });

  it('reports a class without such a type, and an exception', () => {
    expect(reported({ files: LOADER })).toEqual(FOUND);
    expect(
      reported({ rounding: rounding('class Rounding extends SinkException'), files: LOADER }),
    ).toEqual(FOUND);
  });
});

describe('unused classes of several modules', () => {
  function modules(options: {
    readonly used: boolean;
    readonly published?: boolean;
    readonly twice?: boolean;
  }): string[] {
    const root = projectWith({
      [`app/${MAIN}/App.java`]: APP,
      [`lib/${MAIN}/price/Rounding.java`]: rounding('public class Rounding'),
      [`lib/${MAIN}/price/Prices.java`]: rounding('public class Prices'),
      [`lib2/${MAIN}/price/Rounding.java`]: rounding('public class Rounding'),
    });
    const projects = [
      module(root, 'app', {
        classes: ['shop.App'],
        main: options.used ? [['shop.App', 'shop.price.Prices']] : [],
      }),
      module(root, 'lib', {
        classes: ['shop.price.Rounding', 'shop.price.Prices'],
        traits: options.published === true ? ['published'] : [],
      }),
      ...(options.twice === true
        ? [module(root, 'lib2', { classes: ['shop.price.Rounding'] })]
        : []),
    ];
    return summary(
      readUnusedClassFindings(wholeBuild(root, readCompleteProjects(projects)), {
        projects,
        unseenModules: false,
      }),
    );
  }

  it('reports a class of a module that the application uses', () => {
    expect(modules({ used: true })).toEqual([
      `lib/${MAIN}/price/Rounding.java:3 class:shop.price.Rounding`,
    ]);
  });

  it('is silent for a module no application uses, a library, and a class declared twice', () => {
    expect(modules({ used: false })).toEqual([]);
    expect(modules({ used: true, published: true })).toEqual([]);
    expect(modules({ used: true, twice: true })).toEqual([]);
  });
});
