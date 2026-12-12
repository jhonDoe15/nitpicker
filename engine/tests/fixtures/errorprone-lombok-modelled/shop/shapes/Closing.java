package shop.shapes;

import java.io.IOException;
import java.io.InputStream;
import java.nio.file.Files;
import java.nio.file.Path;
import java.util.stream.Stream;
import lombok.Cleanup;

@SuppressWarnings("PrivateConstructorForUtilityClass")
class Closing {
  private static void typed(InputStream src) throws IOException {
    @Cleanup InputStream in = src;
  }

  private static void inferred(InputStream src) throws IOException {
    @Cleanup var in = src;
  }

  private static void dispose(Res res) throws IOException {
    @Cleanup("dispose") Res held = res;
  }

  private static long lines(Path path) throws IOException {
    @Cleanup var lines = Files.lines(path);
    return lines.count();
  }

  private static long typedLines(Path path) throws IOException {
    @Cleanup Stream<String> lines = Files.lines(path);
    return lines.count();
  }

  static class Res {
    void dispose() throws IOException {}
  }
}
