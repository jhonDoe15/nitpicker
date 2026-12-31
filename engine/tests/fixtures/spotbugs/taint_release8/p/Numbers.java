package p;

import java.util.logging.Logger;

class Numbers {
  static final Logger LOG = Logger.getLogger("x");

  static native String text();

  static native char letter();

  void whole(long at) {
    LOG.warning("at " + at);
  }

  void several(int at, double part, boolean open, byte small, short wide) {
    LOG.warning("at " + at + part + open + small + wide + ".");
  }

  void sum(int at) {
    LOG.warning("at " + (at + 1) + " of " + -at);
  }

  void character() {
    LOG.warning("at " + letter());
  }

  void boxed(Integer at, Character letter) {
    LOG.warning("at " + at);
    LOG.warning("at " + letter);
  }

  void joined(int at) {
    LOG.warning("at " + at + text());
    String line = "a";
    line += at;
    LOG.warning(line);
  }

  void call() {
    LOG.warning("at " + text().length() + text().charAt(0));
    LOG.warning("at " + text().length());
  }
}
