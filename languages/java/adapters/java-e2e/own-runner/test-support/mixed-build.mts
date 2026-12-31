const BUILD = `plugins {
  id 'java'
  id 'org.jetbrains.kotlin.jvm' version '2.2.21'
}
repositories { mavenCentral() }
dependencies {
  implementation 'com.google.guava:guava:33.4.8-jre'
  implementation 'org.slf4j:slf4j-api:2.0.17'
}
`;

const JAVA_MAIN = `package demo;

public class Greeter {
    public String greet(Names names) {
        String unused = "";
        return "hello " + names.first().toUpperCase();
    }
}
`;

const KOTLIN_MAIN = `package demo

import com.google.common.base.Strings

class Names {
    fun first(): String = Strings.nullToEmpty(java.io.FileReader("names.txt").readText())

    fun folder() {
        java.io.File("names").mkdir()
    }

    fun stamp(): String = java.util.Date().toString()

    fun greeting(): String = Greeter().greet(this)
}
`;

const KOTLIN_TEST = `package demo

class NamesTest {
    fun check(): String = Names().greeting() + Greeter().greet(Names())
}
`;

/** Java and Kotlin classes that use each other, under the Java preset. */
export const MIXED_BUILD = {
  'settings.gradle': "rootProject.name = 'mixed'\n",
  'build.gradle': BUILD,
  'src/main/java/demo/Greeter.java': JAVA_MAIN,
  'src/main/kotlin/demo/Names.kt': KOTLIN_MAIN,
  'src/test/kotlin/demo/NamesTest.kt': KOTLIN_TEST,
};
