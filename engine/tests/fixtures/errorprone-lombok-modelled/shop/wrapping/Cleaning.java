package shop.wrapping;

import java.io.FileInputStream;
import java.io.IOException;
import java.io.InputStream;
import java.io.UncheckedIOException;
import java.nio.file.Files;
import java.nio.file.Path;
import java.util.concurrent.locks.Lock;
import java.util.stream.Stream;
import lombok.Cleanup;

public class Cleaning {
  private final Lock lock;

  public Cleaning(Lock lock) {
    this.lock = lock;
  }

  public int read(String path) throws IOException {
    @Cleanup InputStream in = new FileInputStream(path);
    return in.read();
  }

  public void unused(String path) throws IOException {
    @Cleanup InputStream in = new FileInputStream(path);
  }

  public void custom() {
    @Cleanup("dispose") Pool pool = new Pool();
    pool.use();
  }

  public void nested(String first, String second) throws IOException {
    @Cleanup InputStream a = new FileInputStream(first);
    @Cleanup InputStream b = new FileInputStream(second);
    a.read();
    b.read();
  }

  public Runnable lambda(String path) {
    return () -> {
      try {
        @Cleanup InputStream in = new FileInputStream(path);
        in.read();
      } catch (IOException e) {
        throw new UncheckedIOException(e);
      }
    };
  }

  public long stream(Path path) throws IOException {
    @Cleanup Stream<String> lines = Files.lines(path);
    return lines.count();
  }

  public void locked(String path) throws IOException {
    lock.lock();
    @Cleanup InputStream in = new FileInputStream(path);
    try {
      in.read();
    } finally {
      lock.unlock();
    }
  }

  public String pick(String path, Sneaky.Kind kind) throws IOException {
    @Cleanup InputStream in = new FileInputStream(path);
    switch (kind) {
      case ONE:
        return "one";
      case TWO:
        return "two";
      default:
        throw new IllegalArgumentException();
    }
  }

  public void reassigned(String path) throws IOException {
    @Cleanup InputStream in = new FileInputStream(path);
    int read = in.read();
    read = in.read();
  }

  public static int open(String path) throws IOException {
    @Cleanup InputStream in = new FileInputStream(path);
    int value = in.read();
    return value;
  }

  static class Pool {
    void use() {}

    void dispose() {}
  }
}
