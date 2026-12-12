package shop.wrapping;

import java.io.IOException;
import java.io.InputStream;
import lombok.SneakyThrows;

public class Sneaky {
  private final InputStream in;

  @SneakyThrows
  public Sneaky(InputStream in) {
    this.in = in;
    in.read();
  }

  @SneakyThrows
  public Sneaky() {
    this(System.in);
  }

  @SneakyThrows
  public Sneaky(String name, InputStream in) {
    this(in);
    Thread.sleep(name.length());
  }

  @SneakyThrows
  public int read() {
    return in.read();
  }

  @SneakyThrows(IOException.class)
  public int readDeclared() throws IOException {
    return in.read();
  }

  @SneakyThrows
  public void sleep() {
    Thread.sleep(10);
  }

  @SneakyThrows({IOException.class, InterruptedException.class})
  public void both() {
    Thread.sleep(1);
    in.read();
  }

  @SneakyThrows
  public void swallow() {
    try {
      Thread.sleep(1);
    } catch (Exception e) {
      System.out.println(e);
    }
  }

  @SneakyThrows
  public static void declared() throws Exception {
    Thread.sleep(1);
  }

  @SneakyThrows
  public void empty() {}

  public Runnable anonymous() {
    return new Runnable() {
      @SneakyThrows
      @Override
      public void run() {
        Thread.sleep(1);
      }
    };
  }

  @SneakyThrows
  public void unused() {
    try {
      in.read();
    } catch (IOException e) {
      throw new IllegalStateException("read failed");
    }
  }

  @SneakyThrows
  public void print() {
    try {
      in.read();
    } catch (IOException e) {
      e.printStackTrace();
    }
  }

  @SneakyThrows
  public void quiet() {
    try {
      in.read();
    } catch (IOException e) {
    }
  }

  @SneakyThrows
  public void interrupted() {
    try {
      Thread.sleep(1);
    } catch (InterruptedException e) {
      Thread.interrupted();
    }
  }

  @SneakyThrows
  public String pick(Kind kind) {
    switch (kind) {
      case ONE:
        return "one";
      case TWO:
        return "two";
      default:
        throw new IllegalArgumentException();
    }
  }

  @SneakyThrows
  public void runnable() {
    Runnable task = () -> System.out.println(in);
    task.run();
  }

  @SneakyThrows(Exception.class)
  public void generic() throws InterruptedException {
    Thread.sleep(1);
  }

  public enum Kind {
    ONE,
    TWO
  }
}
