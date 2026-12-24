package nitpicker.host.exchange;

import java.nio.charset.Charset;
import java.nio.charset.StandardCharsets;
import java.util.List;

public record JobResult(List<byte[]> frames) {
  static JobResult of(int code, byte[] out, byte[] err) {
    return new JobResult(
        List.of(Integer.toString(code).getBytes(StandardCharsets.UTF_8), out, err));
  }

  public static JobResult ofFailure(Throwable failure, Charset charset) {
    return of(1, new byte[0], failure.toString().getBytes(charset));
  }
}
