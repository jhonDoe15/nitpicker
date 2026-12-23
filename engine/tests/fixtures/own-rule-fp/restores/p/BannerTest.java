package p;

import java.io.ByteArrayOutputStream;
import java.io.PrintStream;
import org.junit.jupiter.api.Test;

class BannerTest {
  public void run() {}

  private final ByteArrayOutputStream buffer = new ByteArrayOutputStream();

  @Test
  void printsBanner() {
    PrintStream saved = System.out;
    System.setOut(new PrintStream(buffer));
    run();
    System.setOut(saved);
  }


  @Test
  void restoresLocaleAndProperty() {
    java.util.Locale locale = java.util.Locale.getDefault();
    String old = System.getProperty("a");
    java.util.Locale.setDefault(java.util.Locale.US);
    System.setProperty("a", "1");
    java.util.Locale.setDefault(locale);
    System.setProperty("a", old);
  }

  @Test
  void onlyRedirects(PrintStream given) {
    System.setOut(given);
    PrintStream saved = System.out;
    System.setOut(saved);
  }

  @Test
  void otherValue(PrintStream given) {
    PrintStream saved = System.err;
    System.setOut(given);
    System.setOut(saved);
    String old = System.getProperty("b");
    System.setProperty("a", "1");
    System.setProperty("a", old);
  }
}
