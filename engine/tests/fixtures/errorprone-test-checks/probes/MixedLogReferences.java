package probes;

import static org.junit.Assert.assertTrue;
import static org.junit.Assert.assertEquals;

import java.io.IOException;
import java.util.function.Consumer;
import java.util.function.Supplier;
import org.junit.Test;

public class MixedLogReferences {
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
  public void refMixedInstance() {
    try {
      thrower();
    } catch (IOException expected) {
      Consumer<String> c = util::logMixed;
    }
  }

  @Test
  public void refMixedStatic() {
    try {
      thrower();
    } catch (IOException expected) {
      java.util.function.IntConsumer c = Util::logMixed;
    }
  }

  @Test
  public void refAnonymousLog() {
    try {
      thrower();
    } catch (IOException expected) {
      Runnable r = new Object() { void logX() {} }::logX;
    }
  }
}
