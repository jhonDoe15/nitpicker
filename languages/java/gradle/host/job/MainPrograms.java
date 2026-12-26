package nitpicker.host.job;

import java.io.File;
import java.net.MalformedURLException;
import java.net.URL;
import java.nio.file.Path;
import java.util.Arrays;
import java.util.List;
import java.util.Map;
import java.util.Properties;
import java.util.concurrent.ConcurrentHashMap;
import java.util.function.Consumer;
import nitpicker.host.exchange.JobOutput;
import nitpicker.host.exchange.JobRequest;
import nitpicker.host.exchange.JobResult;
import nitpicker.host.io.JobStreams;
import nitpicker.host.io.ToolThreads;
import nitpicker.host.load.Exit;
import nitpicker.host.load.HostLoader;

final class MainPrograms {
  private static final String SEPARATOR = "\u001f";

  private final Map<String, HostLoader> warm = new ConcurrentHashMap<>();

  JobResult run(JobRequest request, Consumer<JobResult> leave) {
    if (!"fresh".equals(request.loading())) {
      HostLoader kept = warm.computeIfAbsent(request.paths(), MainPrograms::newLoader);
      return runLoaded(request, kept, leave);
    }
    try (HostLoader loader = newLoader(request.paths())) {
      return runLoaded(request, loader, leave);
    }
  }

  private static JobResult runLoaded(
      JobRequest request, HostLoader loader, Consumer<JobResult> leave) {
    JobOutput output = JobOutput.empty();
    Properties properties = (Properties) System.getProperties().clone();
    JobStreams.begin(output.out(), output.err());
    ToolThreads.use(loader);
    try {
      applyProperties(request);
      MainThread main = new MainThread(loader, request, output.leaving(leave));
      JobResult result = output.endedWith(main.run());
      if (!main.endsInTime()) {
        leave.accept(result);
      }
      return result;
    } finally {
      JobStreams.end();
      Exit.finish();
      System.setProperties(properties);
    }
  }

  private static void applyProperties(JobRequest request) {
    System.setProperty(
        "java.class.path", String.join(File.pathSeparator, entries(request.paths())));
    System.setProperty("user.dir", Path.of(request.directory()).toString());
    System.setProperty(
        "sun.java.command", request.target() + " " + String.join(" ", request.arguments()));
  }

  private static List<String> entries(String classpath) {
    return Arrays.stream(classpath.split(SEPARATOR, -1)).filter(entry -> !entry.isEmpty()).toList();
  }

  private static HostLoader newLoader(String classpath) {
    return new HostLoader(entries(classpath).stream().map(MainPrograms::url).toArray(URL[]::new));
  }

  private static URL url(String entry) {
    try {
      return Path.of(entry).toUri().toURL();
    } catch (MalformedURLException broken) {
      throw new IllegalArgumentException(entry, broken);
    }
  }
}
