package probes;

import static org.junit.Assert.assertTrue;
import static org.junit.Assert.assertEquals;

import java.io.IOException;
import java.util.function.Consumer;
import java.util.function.Supplier;
import org.junit.Test;

public class LogReferences {
  static class MyLogger {
    void info(String s) {}
    static void sinfo(String s) {}
  }
  static class Util {
    static void logStatic(String s) {}
    void plain(String s) {}
    void logMixed(String s) {}
    static void logMixed(int s) {}
  }

  MyLogger logger = new MyLogger();
  Util util = new Util();
  boolean flag;
  boolean shadow;

  void thrower() throws IOException {}
  void logIt(String s) {}
  static void logStaticOwn(String s) {}

  @Test
  public void refThisLog() {
    try {
      thrower();
    } catch (IOException expected) {
      Consumer<String> c = this::logIt;
    }
  }

  @Test
  public void refLoggerInfo() {
    try {
      thrower();
    } catch (IOException expected) {
      Consumer<String> c = logger::info;
    }
  }

  @Test
  public void refLoggerUnbound() {
    try {
      thrower();
    } catch (IOException expected) {
      java.util.function.BiConsumer<MyLogger, String> c = MyLogger::info;
    }
  }

  @Test
  public void refStaticLoggerMethod() {
    try {
      thrower();
    } catch (IOException expected) {
      Consumer<String> c = MyLogger::sinfo;
    }
  }

  @Test
  public void refStaticLog() {
    try {
      thrower();
    } catch (IOException expected) {
      Consumer<String> c = Util::logStatic;
    }
  }

  @Test
  public void refStaticLogOwn() {
    try {
      thrower();
    } catch (IOException expected) {
      Consumer<String> c = LogReferences::logStaticOwn;
    }
  }

  @Test
  public void refPlain() {
    try {
      thrower();
    } catch (IOException expected) {
      Consumer<String> c = util::plain;
    }
  }

  @Test
  public void refNew() {
    try {
      thrower();
    } catch (IOException expected) {
      Supplier<MyLogger> c = MyLogger::new;
    }
  }

  @Test
  public void refSuperToString() {
    try {
      thrower();
    } catch (IOException expected) {
      Supplier<String> c = super::toString;
    }
  }

  @Test
  public void newLogger() {
    try {
      thrower();
    } catch (IOException expected) {
      new MyLogger();
    }
  }

  @Test
  public void refNewUtil() {
    try {
      thrower();
    } catch (IOException expected) {
      Supplier<Util> c = Util::new;
    }
  }

  @Test
  public void refNewLoggerArray() {
    try {
      thrower();
    } catch (IOException expected) {
      java.util.function.IntFunction<MyLogger[]> c = MyLogger[]::new;
    }
  }

  @Test
  public void refInLambdaLog() {
    try {
      thrower();
    } catch (IOException expected) {
      Runnable r = () -> logIt("x");
    }
  }
}
