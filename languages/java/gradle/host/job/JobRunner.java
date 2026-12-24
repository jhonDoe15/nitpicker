package nitpicker.host.job;

import java.nio.charset.Charset;
import java.util.List;
import java.util.function.Consumer;
import nitpicker.host.exchange.JobRequest;
import nitpicker.host.exchange.JobResult;

public final class JobRunner {
  private final MainPrograms programs = new MainPrograms();
  private final JdkTools tools;

  public JobRunner(Charset charset) {
    tools = new JdkTools(charset);
  }

  public JobResult run(List<String> frames, Consumer<JobResult> leave) {
    JobRequest request = JobRequest.of(frames);
    return "tool".equals(request.kind()) ? tools.run(request, leave) : programs.run(request, leave);
  }
}
