package nitpicker.host.job;

import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertNull;
import static org.junit.jupiter.api.Assertions.assertTrue;

import java.io.IOException;
import java.net.URISyntaxException;
import java.nio.charset.StandardCharsets;
import java.nio.file.Files;
import java.nio.file.Path;
import java.util.ArrayList;
import java.util.Arrays;
import java.util.List;
import java.util.Locale;
import java.util.stream.Collectors;
import nitpicker.host.exchange.JobResult;
import nitpicker.host.io.JobStreams;
import nitpicker.host.job.probe.Probe;
import org.junit.jupiter.api.BeforeEach;
import org.junit.jupiter.api.Test;
import org.junit.jupiter.api.Timeout;
import org.junit.jupiter.api.io.TempDir;
import org.junit.jupiter.params.ParameterizedTest;
import org.junit.jupiter.params.provider.CsvSource;
import org.junit.jupiter.params.provider.ValueSource;

@Timeout(30)
class JobRunnerTest {
  @TempDir private Path work;

  private final JobRunner runner = new JobRunner(StandardCharsets.UTF_8);
  private final List<String> replies = new ArrayList<>();

  @BeforeEach
  void hostTheStreams() {
    JobStreams.install(StandardCharsets.UTF_8);
  }

  @Test
  void keepsAProgramLoadedBetweenWarmRuns() {
    assertEquals("0|1\n|", run("warm", "runs"));
    assertEquals("0|2\n|", run("warm", "runs"));
    assertEquals("0|1\n|", run("fresh", "runs"));
  }

  @Test
  void givesTheProgramItsDirectoryAndCommandAndTakesItsPropertiesBack() {
    String before = System.getProperty("user.dir");

    assertEquals(
        "0|" + work + " " + Probe.class.getName() + " properties\n|", run("warm", "properties"));
    assertEquals("0||", run("warm", "leak-property"));

    assertEquals(before, System.getProperty("user.dir"));
    assertNull(System.getProperty("probe.leak"));
  }

  @ParameterizedTest
  @CsvSource({
    "error-stream, '0||problem\n'",
    "exit 5, 5||",
    "runtime-exit, 4||",
    "exit-reference, 3||",
    "runtime-references, '9|true\n|'",
    "runtime-reference-unbound, 2||",
    "exit-stops-thread, 6||",
    "exit-twice, 3||",
    "print-after-exit, 6||",
    "hook, '0|true\nhook ran\n|'",
    "halt, 9||",
    "thread, '0|late\n|'",
    "daemon, 0||",
  })
  void answersWithTheStatusAndOutputOfTheProgram(String arguments, String expected) {
    assertEquals(expected, run("fresh", arguments.split(" ")));
    assertEquals(List.of(), replies);
  }

  @Test
  void answersAnUncaughtExceptionTheWayTheJavaCommandDoes() {
    List<String> lines = run("fresh", "throw").lines().toList();

    assertEquals(
        "1||Exception in thread \"main\" java.lang.IllegalStateException: boom", lines.get(0));
    assertTrue(lines.get(1).contains("Probe.main"), lines.get(1));
  }

  @Test
  void showsTheUncaughtExceptionOfAnotherThread() {
    String answer = run("fresh", "thread-throws");

    assertTrue(
        answer.startsWith(
            "0||Exception in thread \"worker\" java.lang.IllegalStateException: boom\n"),
        answer);
  }

  @ParameterizedTest
  @CsvSource({
    "exit-elsewhere, 7||",
    "halt-elsewhere, 8||",
    "exit-beside-thread, 6||",
    "halt-in-hook, 5||",
  })
  void leavesTheHostWhenAnExitCannotEndEveryThread(String argument, String reply) {
    assertEquals(reply, run("fresh", argument));
    assertEquals(List.of(reply), replies);
  }

  @Test
  void answersThatAMainClassIsMissing() {
    assertEquals(
        "1||Error: Could not find or load main class no.Such\n",
        text(send("run", "warm", "no.Such", work.toString(), "\u001f")));
  }

  @Test
  void runsAToolOfTheJdkWithItsFlags() throws IOException {
    Locale before = Locale.getDefault();

    String help =
        text(
            send(
                "tool",
                "",
                "javac",
                work.toString(),
                "",
                "-J-Xmx9m",
                "-J-Dbare",
                "-J-Dprobe.flag=on",
                "-version"));

    assertEquals("0|javac " + System.getProperty("java.version") + "\n|", help);
    assertEquals(before, Locale.getDefault());
    assertNull(System.getProperty("probe.flag"));
  }

  @ParameterizedTest
  @ValueSource(strings = {"-J-Duser.country=USA", "-J-Duser.language=en_US", "-J-D=nameless"})
  void runsAToolDespiteAFlagItCannotUse(String flag) {
    String answer = text(send("tool", "", "javac", work.toString(), "", flag, "-version"));

    assertEquals("0|javac " + System.getProperty("java.version") + "\n|", answer);
  }

  @Test
  void writesTheOutputOfAToolToAFile() throws IOException {
    Path file = work.resolve("out.txt");

    assertEquals(
        "0||", text(send("tool", "", "javac", work.toString(), file.toString(), "-version")));

    assertTrue(Files.readString(file).startsWith("javac "));
  }

  @Test
  void answersThatAToolOrItsOutputFileIsMissing() {
    Path nowhere = work.resolve("none/out.txt");

    assertEquals(
        "1||No tool named nope in this JDK\n", text(send("tool", "", "nope", work.toString(), "")));
    assertEquals(
        "1||java.nio.file.NoSuchFileException: " + nowhere,
        text(send("tool", "", "javac", work.toString(), nowhere.toString())));
  }

  private String run(String loader, String... arguments) {
    List<String> request =
        new ArrayList<>(List.of("run", loader, Probe.class.getName(), work.toString(), classes()));
    request.addAll(Arrays.asList(arguments));
    return text(send(request.toArray(new String[0])));
  }

  private JobResult send(String... request) {
    return runner.run(List.of(request), reply -> replies.add(text(reply)));
  }

  private static String text(JobResult result) {
    return result.frames().stream()
        .map(frame -> new String(frame, StandardCharsets.UTF_8))
        .collect(Collectors.joining("|"));
  }

  private static String classes() {
    try {
      return Path.of(Probe.class.getProtectionDomain().getCodeSource().getLocation().toURI())
          .toString();
    } catch (URISyntaxException impossible) {
      throw new IllegalStateException(impossible);
    }
  }
}
