package nitpicker.host;

import java.io.IOException;
import java.io.OutputStream;
import java.util.concurrent.atomic.AtomicBoolean;
import nitpicker.host.exchange.JobResult;

final class Reply {
  private final AtomicBoolean answered = new AtomicBoolean();
  private final OutputStream out;

  Reply(OutputStream out) {
    this.out = out;
  }

  void send(JobResult result) {
    if (answered.compareAndSet(false, true)) {
      try {
        Wire.write(out, result.frames());
      } catch (IOException clientLeft) {
        return;
      }
    }
  }
}
