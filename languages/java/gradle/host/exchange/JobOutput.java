package nitpicker.host.exchange;

import java.io.ByteArrayOutputStream;
import java.util.function.Consumer;
import java.util.function.IntConsumer;
import nitpicker.host.io.JobStreams;

public record JobOutput(ByteArrayOutputStream out, ByteArrayOutputStream err) {
  public static JobOutput empty() {
    return new JobOutput(new ByteArrayOutputStream(), new ByteArrayOutputStream());
  }

  public JobResult endedWith(int code) {
    JobStreams.end();
    return JobResult.of(code, out.toByteArray(), err.toByteArray());
  }

  public IntConsumer leaving(Consumer<JobResult> leave) {
    return code -> leave.accept(endedWith(code));
  }
}
