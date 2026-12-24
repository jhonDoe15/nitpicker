package nitpicker.errorprone.arguments;

import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertTrue;

import java.io.File;
import java.util.List;
import java.util.stream.Stream;
import org.junit.jupiter.api.Test;
import org.junit.jupiter.params.ParameterizedTest;
import org.junit.jupiter.params.provider.Arguments;
import org.junit.jupiter.params.provider.MethodSource;

class ArgumentsTest {
  private static final String OWN = "--project-arg=";

  static Stream<Arguments> levels() {
    return Stream.of(
        Arguments.of(List.of("--release=17"), "--release 17"),
        Arguments.of(List.of("--source=11", "--target=17"), "-source 11 -target 17"),
        Arguments.of(
            List.of("--release=17", OWN + "--add-opens", OWN + "java.base/x=ALL-UNNAMED"),
            "--release 17"),
        Arguments.of(
            List.of("--release=17", OWN + "--add-exports", OWN + "java.base/x=ALL-UNNAMED"),
            "--add-exports=java.base/x=ALL-UNNAMED -source 17 -target 17"),
        Arguments.of(
            List.of(
                OWN + "--enable-preview", OWN + "-Akey=1", OWN + "-Werror", OWN + "--add-reads"),
            "--enable-preview -Akey=1"));
  }

  @ParameterizedTest
  @MethodSource("levels")
  void keepsTheLevelAndTheArgumentsJavacNeeds(List<String> lines, String expected) {
    assertEquals(expected + " -sourcepath ", String.join(" ", JavacOptions.of(lines, List.of())));
  }

  @Test
  void leavesTheSourcePathOfAModuleAlone() {
    assertEquals(
        List.of(),
        JavacOptions.of(List.of(ArgumentsFile.TEST_ONLY), List.of("a/module-info.java")));
    assertEquals(
        List.of("--module-source-path=x"),
        JavacOptions.of(List.of("--module-source-path=x"), List.of()));
  }

  @Test
  void parsesAFileAsTheCompileDoes() {
    List<String> options =
        List.of("-d", "out", "-source", "17", "--release=21", "--source=9", "--enable-preview");

    assertEquals(
        List.of("-proc:none", "-source", "17", "--release=21", "--source=9", "--enable-preview"),
        JavacOptions.parseOptions(options));
    assertEquals(List.of("-proc:none"), JavacOptions.parseOptions(List.of("-encoding")));
  }

  @Test
  void putsTheToolsFirstOnTheProcessorPath() {
    String path = Options.PROCESSOR_PATH;

    assertEquals(
        List.of(path, "tool" + File.pathSeparator + "own"),
        ArgumentsFile.withTools(List.of(path, "own"), "tool"));
    assertEquals(List.of(path, "tool"), ArgumentsFile.withTools(List.of(path, ""), "tool"));
    assertEquals(List.of(path, "tool", "-g"), ArgumentsFile.withTools(List.of("-g"), "tool"));
    assertEquals(List.of("-g"), ArgumentsFile.withTools(List.of("-g"), ""));
  }

  @Test
  void readsNoValueBehindTheLastOption() {
    assertTrue(Options.value(List.of("-d"), "-d").isEmpty());
    assertEquals(List.of("-d", "b"), Options.replaced(List.of("-d", "a"), "-d", old -> "b"));
    assertEquals(List.of("-g"), Options.replaced(List.of("-g"), "-d", old -> "b"));
  }
}
