package nitpicker.host;

import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertFalse;
import static org.junit.jupiter.api.Assertions.assertTrue;

import java.io.File;
import java.io.IOException;
import java.io.UncheckedIOException;
import java.net.UnixDomainSocketAddress;
import java.nio.ByteBuffer;
import java.nio.channels.Channels;
import java.nio.channels.SocketChannel;
import java.nio.charset.StandardCharsets;
import java.nio.file.Files;
import java.nio.file.Path;
import java.util.Arrays;
import java.util.List;
import java.util.concurrent.CountDownLatch;
import java.util.concurrent.TimeUnit;
import java.util.function.BooleanSupplier;
import nitpicker.host.io.JobStreams;
import nitpicker.host.job.probe.Probe;
import org.junit.jupiter.api.AfterEach;
import org.junit.jupiter.api.BeforeEach;
import org.junit.jupiter.api.Test;
import org.junit.jupiter.api.Timeout;
import org.junit.jupiter.api.io.TempDir;

@Timeout(30)
class ToolHostTest {
  private static final long NO_PROCESS = Long.MAX_VALUE;

  @TempDir private Path directory;

  private final CountDownLatch stopped = new CountDownLatch(1);
  private Thread server = new Thread(() -> {});

  @BeforeEach
  void hostTheStreams() {
    JobStreams.install(StandardCharsets.UTF_8);
  }

  @AfterEach
  void stopTheHost() throws InterruptedException {
    server.interrupt();
    server.join();
  }

  @Test
  void announcesItsProcessAndAnswersAPing() throws IOException, InterruptedException {
    start(ProcessHandle.current().pid());

    assertEquals(List.of("pong"), firstAnswer("ping"));
    assertEquals(Long.toString(ProcessHandle.current().pid()), Files.readString(file(".ready")));
  }

  @Test
  void runsOneJobAfterAnother() throws IOException, InterruptedException {
    start(ProcessHandle.current().pid());

    assertEquals(List.of("0", "done\n", ""), job("say", "done"));
    assertEquals(List.of("0", "again\n", ""), job("say", "again"));
    assertFalse(Files.exists(file(".busy")));
  }

  @Test
  void waitsForAThreadThatOutlivesMain() throws IOException, InterruptedException {
    start(ProcessHandle.current().pid());

    assertEquals(List.of("0", "late\n", ""), job("thread"));
  }

  @Test
  void answersBusyWhileAJobRuns() throws IOException, InterruptedException {
    start(ProcessHandle.current().pid());
    Path gate = directory.resolve("gate");
    try (SocketChannel running = connect()) {
      send(running, request("wait", gate.toString()));
      assertEquals(List.of("started"), read(running));
      assertTrue(Files.exists(file(".busy")));

      assertEquals(List.of("busy"), firstAnswer(request("say", "done")));

      Files.createFile(gate);
      assertEquals(List.of("0", "", ""), read(running));
    }
  }

  @Test
  void answersAJobItCannotRead() throws IOException, InterruptedException {
    start(ProcessHandle.current().pid());

    try (SocketChannel client = connect()) {
      send(client, "run");
      assertEquals(List.of("started"), read(client));
      List<String> answer = read(client);
      assertEquals("1", answer.get(0));
      assertTrue(answer.get(2).contains("IndexOutOfBoundsException"), answer.get(2));
    }
  }

  @Test
  void survivesAClientThatLeaves() throws IOException, InterruptedException {
    start(ProcessHandle.current().pid());
    Path gate = directory.resolve("gate");
    connect().close();
    try (SocketChannel client = connect()) {
      send(client, request("wait", gate.toString()));
      assertEquals(List.of("started"), read(client));
    }
    Files.createFile(gate);

    waitUntil(() -> !Files.exists(file(".busy")));
    waitUntil(this::isFree);
    assertEquals(List.of("0", "done\n", ""), job("say", "done"));
  }

  @Test
  void removesItsFilesBeforeItAnswersAnExitFromAnotherThread()
      throws IOException, InterruptedException {
    start(ProcessHandle.current().pid());

    assertEquals("7", job("exit-elsewhere").get(0));

    assertFalse(Files.exists(file(".sock")));
    assertFalse(Files.exists(file(".ready")));
    stopped.await();
  }

  @Test
  void stopsWhenItsOwnerIsGone() throws InterruptedException {
    start(NO_PROCESS);

    assertTrue(stopped.await(10, TimeUnit.SECONDS));
  }

  @Test
  void stopsWhenItsDirectoryIsGone() throws IOException, InterruptedException {
    Path own = Files.createDirectory(directory.resolve("own"));
    serve(new HostFiles(own, "key"), ProcessHandle.current().pid());
    waitUntil(() -> Files.exists(own.resolve("key.ready")));

    Files.delete(own.resolve("key.ready"));
    Files.delete(own.resolve("key.sock"));
    Files.delete(own);

    assertTrue(stopped.await(10, TimeUnit.SECONDS));
  }

  private void start(long owner) {
    serve(new HostFiles(directory, "key"), owner);
    waitUntil(() -> owner == NO_PROCESS || Files.exists(file(".ready")));
  }

  private void serve(HostFiles files, long owner) {
    HostLife life = new HostLife(files, owner, stopped::countDown);
    ToolHost host = new ToolHost(life, StandardCharsets.UTF_8);
    server =
        new Thread(
            () -> {
              try {
                host.serve();
              } catch (IOException interrupted) {
                Thread.currentThread().interrupt();
              }
            });
    server.start();
  }

  private boolean isFree() {
    try (SocketChannel client = connect()) {
      send(client, "no job");
      boolean free = !read(client).equals(List.of("busy"));
      Channels.newInputStream(client).readAllBytes();
      return free;
    } catch (IOException gone) {
      throw new UncheckedIOException(gone);
    }
  }

  private static void waitUntil(BooleanSupplier condition) {
    while (!condition.getAsBoolean()) {
      if (Thread.currentThread().isInterrupted()) {
        throw new IllegalStateException("timed out");
      }
      Thread.onSpinWait();
    }
  }

  private Path file(String suffix) {
    return directory.resolve("key" + suffix);
  }

  private String[] request(String... arguments) {
    String classes = System.getProperty("java.class.path").replace(File.pathSeparator, "\u001f");
    String[] frames = {"run", "warm", Probe.class.getName(), directory.toString(), classes};
    String[] all = Arrays.copyOf(frames, frames.length + arguments.length);
    System.arraycopy(arguments, 0, all, frames.length, arguments.length);
    return all;
  }

  private List<String> job(String... arguments) throws IOException {
    try (SocketChannel client = connect()) {
      send(client, request(arguments));
      assertEquals(List.of("started"), read(client));
      List<String> answer = read(client);
      assertEquals(-1, client.read(ByteBuffer.allocate(1)));
      return answer;
    }
  }

  private List<String> firstAnswer(String... frames) throws IOException {
    try (SocketChannel client = connect()) {
      send(client, frames);
      return read(client);
    }
  }

  private SocketChannel connect() throws IOException {
    return SocketChannel.open(UnixDomainSocketAddress.of(file(".sock")));
  }

  private static void send(SocketChannel client, String... frames) throws IOException {
    Wire.writeStrings(Channels.newOutputStream(client), frames);
  }

  private static List<String> read(SocketChannel client) throws IOException {
    return Wire.readStrings(Channels.newInputStream(client));
  }
}
