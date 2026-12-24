package nitpicker.host;

import java.io.IOException;
import java.io.InputStream;
import java.io.OutputStream;
import java.net.StandardProtocolFamily;
import java.net.UnixDomainSocketAddress;
import java.nio.channels.Channels;
import java.nio.channels.ServerSocketChannel;
import java.nio.channels.SocketChannel;
import java.nio.charset.Charset;
import java.nio.charset.StandardCharsets;
import java.nio.file.Files;
import java.nio.file.Path;
import java.nio.file.attribute.PosixFilePermissions;
import java.util.List;
import java.util.concurrent.Executors;
import java.util.concurrent.Future;
import java.util.concurrent.ScheduledExecutorService;
import java.util.concurrent.ThreadFactory;
import java.util.concurrent.TimeUnit;
import java.util.concurrent.atomic.AtomicBoolean;
import nitpicker.host.exchange.JobResult;
import nitpicker.host.io.HostHeap;
import nitpicker.host.io.JobStreams;
import nitpicker.host.io.ToolThreads;
import nitpicker.host.job.JobRunner;

public final class ToolHost {
  private static final long WATCH_MILLIS = 1000;

  private final HostFiles files;
  private final HostLife life;
  private final JobRunner runner;
  private final HostHeap heap = HostHeap.ofJvm();
  private final AtomicBoolean busy = new AtomicBoolean();
  private final ThreadFactory connections = daemons("host-connection");
  private final ScheduledExecutorService watchdog =
      Executors.newSingleThreadScheduledExecutor(daemons("host-watchdog"));

  ToolHost(HostLife life, Charset charset) {
    this.life = life;
    files = life.files();
    runner = new JobRunner(charset);
  }

  public static void main(String[] args) throws IOException {
    ToolThreads.install();
    Charset charset = HostCharset.of(System.getProperties());
    HostFiles files = new HostFiles(Path.of(args[0]), args[1]);
    HostLife life =
        new HostLife(files, Long.parseLong(args[2]), () -> Runtime.getRuntime().halt(0));
    JobStreams.install(charset);
    new ToolHost(life, charset).serve();
  }

  void serve() throws IOException {
    Files.deleteIfExists(files.socket());
    try (ServerSocketChannel server = ServerSocketChannel.open(StandardProtocolFamily.UNIX)) {
      server.bind(UnixDomainSocketAddress.of(files.socket()));
      Files.setPosixFilePermissions(files.socket(), PosixFilePermissions.fromString("rw-------"));
      Runtime.getRuntime().addShutdownHook(new Thread(files::delete));
      Future<?> watching =
          watchdog.scheduleWithFixedDelay(this::watch, 0, WATCH_MILLIS, TimeUnit.MILLISECONDS);
      try {
        files.announce(ProcessHandle.current().pid());
        acceptJobs(server);
      } finally {
        watching.cancel(false);
      }
    }
  }

  private void acceptJobs(ServerSocketChannel server) throws IOException {
    while (true) {
      SocketChannel connection = server.accept();
      connections.newThread(() -> handle(connection)).start();
    }
  }

  private static ThreadFactory daemons(String name) {
    return task -> {
      Thread thread = new Thread(task, name);
      thread.setDaemon(true);
      return thread;
    };
  }

  private void watch() {
    if (life.isWanted()) {
      heap.collectWhenIdle();
    } else {
      life.end();
    }
  }

  private void handle(SocketChannel connection) {
    try (connection) {
      InputStream in = Channels.newInputStream(connection);
      OutputStream out = Channels.newOutputStream(connection);
      List<String> request = Wire.readStrings(in);
      if (List.of("ping").equals(request)) {
        Wire.writeStrings(out, "pong");
      } else if (!busy.compareAndSet(false, true)) {
        Wire.writeStrings(out, "busy");
      } else {
        runJob(request, out);
      }
    } catch (IOException clientLeft) {
      return;
    }
  }

  private void runJob(List<String> request, OutputStream out) throws IOException {
    Reply reply = new Reply(out);
    JobResult result;
    heap.jobStarted();
    try {
      files.jobStarted();
      Wire.writeStrings(out, "started");
      result = answer(request, reply);
    } finally {
      files.jobEnded();
      heap.jobEnded();
      busy.set(false);
    }
    reply.send(result);
    files.touch();
    heap.collectWhenLarge();
  }

  private JobResult answer(List<String> request, Reply reply) {
    try {
      return runner.run(request, result -> life.endAfter(() -> reply.send(result)));
    } catch (RuntimeException | LinkageError failure) {
      return JobResult.ofFailure(failure, StandardCharsets.UTF_8);
    }
  }
}
