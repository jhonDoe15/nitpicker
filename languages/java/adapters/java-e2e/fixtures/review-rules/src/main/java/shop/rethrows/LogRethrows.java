package shop.rethrows;

import java.io.IOException;
import java.util.logging.Level;
import org.jboss.logging.Logger;
import org.slf4j.LoggerFactory;

public final class LogRethrows {
  private static final org.slf4j.Logger SLF4J = LoggerFactory.getLogger(LogRethrows.class);
  private static final java.util.logging.Logger JUL =
      java.util.logging.Logger.getLogger(LogRethrows.class.getName());
  private static final Logger JBOSS = Logger.getLogger(LogRethrows.class);

  private LogRethrows() {}

  static void banned(String id) throws IOException {
    try {
      read(id);
    } catch (IOException e) {
      SLF4J.error("could not load {}", id, e); // violation: LogAndRethrow
      throw e;
    }
  }

  static void wrapped(String id) {
    try {
      read(id);
    } catch (IOException e) {
      SLF4J.warn("could not load " + e.getMessage()); // violation: LogAndRethrow
      throw new IllegalStateException(id, e);
    }
  }

  static void otherLoggers(String id) {
    try {
      read(id);
    } catch (IOException e) {
      JUL.log(Level.SEVERE, "could not load", e); // violation: LogAndRethrow
      JBOSS.errorf(e, "could not load %s", id); // violation: LogAndRethrow
      throw new IllegalStateException(id, e);
    }
  }

  static void quiet(String id) {
    try {
      read(id);
    } catch (IOException e) {
      SLF4J.debug("could not load {}", id, e);
      SLF4J.info("could not load {}", e.getMessage());
      throw new IllegalStateException(id, e);
    }
  }

  static void withoutException(String id) {
    try {
      read(id);
    } catch (IOException e) {
      SLF4J.error("could not load {}", id);
      throw new IllegalStateException(id, e);
    }
  }

  static void withoutCause(String id) {
    try {
      read(id);
    } catch (IOException e) {
      SLF4J.error("could not load {}", id, e);
      throw new IllegalStateException(id);
    }
  }

  static String handled(String id) {
    try {
      return read(id);
    } catch (IOException e) { // violation: CatchOnlyLogsOrReturnsDefault
      SLF4J.error("could not load {}", id, e);
      return "";
    }
  }

  static void conditional(String id) {
    try {
      read(id);
    } catch (IOException e) {
      SLF4J.error("could not load {}", id, e);
      if (id.isEmpty()) {
        throw new IllegalStateException(id, e);
      }
    }
  }

  private static String read(String id) throws IOException {
    if (id.isEmpty()) {
      throw new IOException(id);
    }
    return id;
  }
}
