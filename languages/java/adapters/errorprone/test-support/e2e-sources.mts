export const WIRED = `package demo;

import org.springframework.beans.factory.annotation.Autowired;
import org.springframework.beans.factory.annotation.Value;

public class Wired {
  @Autowired private Jobs jobs;

  @Value("\${jobs.name}")
  private String name;

  public String describe() {
    return name + jobs.count();
  }
}
`;

export const OWNER = `package demo;

import jakarta.persistence.Entity;
import jakarta.persistence.Id;

@Entity
public class Owner {
  @Id private Long id;
  private String name;

  public Long getId() {
    return id;
  }

  public String getName() {
    return name;
  }

  public void setName(String name) {
    this.name = name;
  }

  public String nickname() {
    return null;
  }
}
`;

export const BEAN = `package demo;

public class Bean {
  private String name;

  public String getName() {
    return name;
  }

  public void setName(String name) {
    this.name = name;
  }
}
`;

export const APPLICATION = `package demo;

import org.springframework.boot.autoconfigure.SpringBootApplication;

@SpringBootApplication
public class DemoApplication {
  public static void main(String[] args) {
    System.setProperty("demo", "on");
  }
}
`;

export const CONFIGURATION = `package demo;

import org.springframework.context.annotation.Configuration;

@Configuration
public class Beans {
  @org.springframework.context.annotation.Bean
  static StringBuilder builder() {
    return new StringBuilder();
  }

  static final class Sizes {
    static int empty() {
      return 0;
    }
  }
}
`;

export const NAMES = `package demo;

import java.util.Locale;

public class Names {
  public static String upper(String name) {
    return name.toUpperCase(Locale.ROOT);
  }
}
`;

export const MIGRATION = `package demo;

public class Migration {

    private enum PARENT_KIND {
        FIRST,
        SECOND,
        THIRD;
    }
}
`;

export const STEPS = `package demo;

public class Steps {
  public static int Count() {
    return 1;
  }
}
`;

export const DEPENDENCIES = `
repositories { mavenCentral() }
dependencies {
    compileOnly 'org.springframework.boot:spring-boot-autoconfigure:3.5.5'
    compileOnly 'org.springframework:spring-context:6.2.10'
    compileOnly 'jakarta.persistence:jakarta.persistence-api:3.1.0'
}
`;

export const SEGMENTS = `package demo;

public final class Segments {
  sealed interface Segment permits And, Leaf {}

  record And(Segment left, Segment right) implements Segment {}

  record Leaf(String value) implements Segment {}
  private Segments() {}

  static int count(Segment segment) {
    return switch (segment) {
      case And(var left, var right) -> count(left) + count(right);
      case Leaf leaf -> 1;
    };
  }
}
`;

export const LEVEL_FORMS: readonly (readonly [string, string, Readonly<Record<string, string>>])[] =
  [
    [
      '--enable-preview with --release',
      `tasks.withType(JavaCompile).configureEach {
    options.release = JavaVersion.current().majorVersion as int
    options.compilerArgs += ['--enable-preview']
}
`,
      {},
    ],
    [
      'an --add-exports of a JDK module',
      `tasks.withType(JavaCompile).configureEach {
    options.compilerArgs += ['--add-exports', 'java.base/sun.nio.ch=ALL-UNNAMED']
}
`,
      {
        'src/main/java/demo/Buffers.java': `package demo;

final class Buffers {
  static boolean direct(Object buffer) {
    return buffer instanceof sun.nio.ch.DirectBuffer;
  }
}
`,
      },
    ],
    [
      'a --patch-module of java.base',
      `def stubs = layout.buildDirectory.dir('stubs')
tasks.register('stubClasses', JavaCompile) {
    source = fileTree('stubs')
    classpath = files()
    destinationDirectory = stubs
    options.compilerArgs += ['--patch-module', "java.base=\${file('stubs')}"]
}
tasks.named('compileJava') {
    dependsOn 'stubClasses'
    options.compilerArgs += ['--patch-module', "java.base=\${stubs.get().asFile}"]
}
`,
      {
        'stubs/java/lang/Patched.java':
          'package java.lang;\n\npublic final class Patched {\n  private Patched() {}\n\n' +
          '  public static int one() {\n    return 1;\n  }\n}\n',
        'src/main/java/demo/Patches.java':
          'package demo;\n\nfinal class Patches {\n  private Patches() {}\n\n' +
          '  static int one() {\n    return Patched.one();\n  }\n}\n',
      },
    ],
    [
      '-source and -target 8',
      `java {
    sourceCompatibility = JavaVersion.VERSION_1_8
    targetCompatibility = JavaVersion.VERSION_1_8
}
`,
      {},
    ],
  ];
