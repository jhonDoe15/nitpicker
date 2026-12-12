package shop.wrapping;

import javax.annotation.concurrent.GuardedBy;
import lombok.*;
import lombok.Locked.Read;

public class Imported {
  @GuardedBy("$lock")
  private int count;

  @GuardedBy("$LOCK")
  private static int total;

  @Read
  public int get() {
    return count;
  }

  @Synchronized
  public static void inc() {
    total++;
  }

  @SneakyThrows
  public static void sleep() throws Exception {
    Thread.sleep(1);
  }

  public static void cleaned(java.nio.file.Path path) throws java.io.IOException {
    @Cleanup java.util.stream.Stream<String> lines = java.nio.file.Files.lines(path);
    lines.count();
  }
}
