package nitpicker.host;

import java.nio.charset.Charset;
import java.util.Optional;
import java.util.Properties;
import java.util.stream.Stream;

final class HostCharset {
  private HostCharset() {}

  static Charset of(Properties properties) {
    return Stream.of("stdout.encoding", "native.encoding")
        .flatMap(name -> Stream.ofNullable(properties.getProperty(name)))
        .flatMap(name -> supported(name).stream())
        .findFirst()
        .orElseGet(Charset::defaultCharset);
  }

  private static Optional<Charset> supported(String name) {
    try {
      return Optional.of(Charset.forName(name));
    } catch (IllegalArgumentException unknown) {
      return Optional.empty();
    }
  }
}
