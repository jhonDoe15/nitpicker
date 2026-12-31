const REPOSITORY = 'repositories { mavenCentral() }\n';

function copied(name: string): string {
  return `package demo;

import java.util.ArrayList;
import java.util.List;

public class ${name} {
    private final List items = new ArrayList();

    public String join(String a, String b) {
        String unused = a;
        if (a == b) {
            return null;
        }
        try {
            Thread.sleep(10);
        } catch (Exception e) {
        }
        items.add(b);
        return new String(a) + b.toString().toLowerCase();
    }

    @Deprecated
    public int hashOf(Object o) {
        return o.hashCode() % 7;
    }

    public boolean equals(Object other) {
        return other instanceof ${name};
    }
}
`;
}

const APP_BUILD = `plugins { id 'java' }
${REPOSITORY}sourceSets {
  jmh
  main { java { exclude 'demo/skip/**' } }
  test { java { exclude '**/*IT.java' } }
  integrationTest { java { srcDirs = ['src/test/java']; include '**/*IT.java' } }
}
dependencies {
  testImplementation(project(':testkit'))
  testImplementation(platform(project(':platform')))
}
`;

/**
 * A root and a module without code, a platform, an extra source set, copies, an excluded file and two sets in one
 * folder.
 */
export const UNUSUAL_BUILD = {
  'settings.gradle': "include 'app', 'empty', 'testkit', 'platform'\n",
  'platform/build.gradle':
    "plugins { id 'java-platform' }\njavaPlatform { allowDependencies() }\n" +
    "dependencies { api(project(':empty')) }\n",
  'empty/build.gradle': `plugins { id 'java' }\n${REPOSITORY}`,
  'testkit/build.gradle': `plugins { id 'java' }\n${REPOSITORY}`,
  'testkit/src/main/java/demo/kit/Kit.java':
    'package demo.kit;\n\npublic class Kit {\n  public int size() {\n    return 1;\n  }\n}\n',
  'app/build.gradle': APP_BUILD,
  'app/src/test/java/demo/FirstTest.java': copied('FirstTest'),
  'app/src/test/java/demo/FirstIT.java': copied('FirstIT'),
  'app/src/main/java/demo/First.java': copied('First'),
  'app/src/main/java/demo/Second.java': copied('Second'),
  'app/src/main/java/demo/skip/Skipped.java':
    'package demo.skip;\n\nclass Skipped {\n  Missing missing;\n}\n',
  'app/src/jmh/java/demo/Third.java': copied('Third'),
};
