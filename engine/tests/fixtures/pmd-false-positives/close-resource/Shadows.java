import static org.mockito.Mockito.mock;

import java.io.Closeable;
import java.io.FileInputStream;
import java.io.IOException;
import java.io.InputStream;
import java.sql.Connection;
import java.sql.DriverManager;
import java.sql.SQLException;

// Calls that Java binds to a method other than the one the class body shows: an enclosing class's `mock`, an
// interface default that is a closer match than the class's own closing helper, a qualified call to a helper that
// does not close, and a chain call a superclass overload answers with a new resource. Each local here stays reported.
final class Shadows {
  static Connection mock(Class<?> type) throws SQLException {
    return DriverManager.getConnection("jdbc:x");
  }

  static final class Inner {
    int outerMock() throws SQLException {
      Connection c = mock(Connection.class);
      return c.getTransactionIsolation();
    }
  }
}

interface Unbinding {
  default void release(InputStream stream) {}
}

final class Conceded implements Unbinding {
  private static void release(Closeable closeable) throws IOException {
    closeable.close();
  }

  int viaDefault(String path) throws IOException {
    InputStream in = new FileInputStream(path);
    try {
      return in.read();
    } finally {
      release(in);
    }
  }
}

final class Parked {
  private static void releaseLater(Closeable closeable) {}

  static final class Vault {
    static void dispose(Closeable closeable) {}
  }

  int viaOwnName(String path) throws IOException {
    InputStream in = new FileInputStream(path);
    try {
      return in.read();
    } finally {
      Parked.releaseLater(in);
    }
  }

  int viaOtherClass(String path) throws IOException {
    InputStream in = new FileInputStream(path);
    try {
      return in.read();
    } finally {
      Vault.dispose(in);
    }
  }
}

class Rooted implements Closeable {
  Rooted with(String label) {
    return new Rooted();
  }

  @Override public void close() {}
}

final class Sprout extends Rooted {
  Sprout with(Object label) {
    return this;
  }
}

final class Grafted {
  void lengthen(Sprout sprout) {
    Rooted grown = sprout.with("x");
    use(grown);
  }

  private static void use(Object value) {}
}
