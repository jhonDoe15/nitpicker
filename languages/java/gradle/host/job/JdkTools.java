package nitpicker.host.job;

import java.io.IOException;
import java.io.OutputStream;
import java.io.PrintStream;
import java.nio.charset.Charset;
import java.nio.file.Files;
import java.nio.file.Path;
import java.util.IllformedLocaleException;
import java.util.List;
import java.util.Locale;
import java.util.Optional;
import java.util.Properties;
import java.util.function.Consumer;
import java.util.spi.ToolProvider;
import nitpicker.host.exchange.JobOutput;
import nitpicker.host.exchange.JobRequest;
import nitpicker.host.exchange.JobResult;
import nitpicker.host.io.JobStreams;
import nitpicker.host.io.ToolThreads;
import nitpicker.host.load.Exit;
import nitpicker.host.load.JobExit;

final class JdkTools {
  private static final String JVM_FLAG = "-J";
  private static final String PROPERTY_FLAG = "-J-D";

  private final Charset charset;

  JdkTools(Charset charset) {
    this.charset = charset;
  }

  JobResult run(JobRequest request, Consumer<JobResult> leave) {
    JobOutput output = JobOutput.empty();
    Properties properties = (Properties) System.getProperties().clone();
    Locale locale = Locale.getDefault();
    try (OutputStream sink = sink(request.paths(), output);
        PrintStream out = new PrintStream(sink, true, charset);
        PrintStream err = new PrintStream(output.err(), true, charset)) {
      applySettings(request);
      localeOf(System.getProperties(), locale).ifPresent(Locale::setDefault);
      Exit.begin(new JobExit(Thread.currentThread(), output.leaving(leave)));
      JobStreams.begin(sink, output.err());
      ToolThreads.reset();
      return output.endedWith(runTool(request, out, err));
    } catch (IOException failure) {
      return JobResult.ofFailure(failure, charset);
    } finally {
      JobStreams.end();
      Exit.finish();
      System.setProperties(properties);
      Locale.setDefault(locale);
    }
  }

  private static OutputStream sink(String file, JobOutput output) throws IOException {
    return file.isEmpty() ? output.out() : Files.newOutputStream(Path.of(file));
  }

  private static void applySettings(JobRequest request) {
    for (String argument : request.arguments()) {
      int equals = argument.indexOf('=');
      if (argument.startsWith(PROPERTY_FLAG) && equals > PROPERTY_FLAG.length()) {
        System.setProperty(
            argument.substring(PROPERTY_FLAG.length(), equals), argument.substring(equals + 1));
      }
    }
    System.setProperty("user.dir", Path.of(request.directory()).toString());
  }

  private static Optional<Locale> localeOf(Properties properties, Locale current) {
    try {
      return Optional.of(
          new Locale.Builder()
              .setLanguage(properties.getProperty("user.language", current.getLanguage()))
              .setRegion(properties.getProperty("user.country", current.getCountry()))
              .build());
    } catch (IllformedLocaleException malformed) {
      return Optional.empty();
    }
  }

  private static int runTool(JobRequest request, PrintStream out, PrintStream err) {
    List<String> arguments =
        request.arguments().stream().filter(argument -> !argument.startsWith(JVM_FLAG)).toList();
    int code =
        ToolProvider.findFirst(request.target())
            .map(tool -> tool.run(out, err, arguments.toArray(String[]::new)))
            .orElseGet(
                () -> {
                  err.println("No tool named " + request.target() + " in this JDK");
                  return 1;
                });
    out.flush();
    err.flush();
    return code;
  }
}
