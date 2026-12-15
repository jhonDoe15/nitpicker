import static org.mockito.Mockito.mock;

import java.io.BufferedInputStream;
import java.io.BufferedReader;
import java.io.Closeable;
import java.io.FileInputStream;
import java.io.IOException;
import java.io.InputStream;
import java.io.InputStreamReader;
import java.io.OutputStream;
import java.sql.Connection;
import java.sql.DriverManager;
import java.sql.SQLException;
import java.util.List;
import java.util.Map;
import java.util.jar.Manifest;
import java.util.zip.ZipInputStream;
import org.hibernate.SessionFactory;
import org.mockito.Mockito;
import java.util.zip.GZIPInputStream;

// Leaks that the positional conditions of the CloseResource exemptions must keep: a store or close that does not run
// on every path, a store the method undoes, a close after a statement that can throw, a local reassigned after it was
// stored or before it was closed, a same-named local of a nested class body or lambda, a helper call that binds
// elsewhere, a constructor that only reads the stream, a wrapper constructor that can throw, a spy over a real
// stream, a value taken from a holder and then removed, a project's own factory getter, a second declarator that can
// throw before the hand-off, and a ZipInputStream, whose Inflater only its own close() frees. Each local declared
// at the top of a method here stays reported, except `out` in secondCloser, which the first statement of the finally
// closes.
final class Strays {
  private Map<String, InputStream> kept;
  private List<InputStream> spare;
  private final ThreadLocal<InputStream> current = new ThreadLocal<>();
  private Manifest manifest;

  private static void release(Closeable closeable) throws IOException {
    if (closeable != null) {
      closeable.close();
    }
  }

  static class Base {
    protected void release(InputStream stream) {}
  }

  static class Offshoot extends Base {
    private static void release(Closeable closeable) throws IOException {
      closeable.close();
    }

    int boundToBase(String path) throws IOException {
      InputStream in = new FileInputStream(path);
      try {
        return in.read();
      } finally {
        release(in);
      }
    }
  }

  enum Mode {
    ONLY;

    void release(Closeable closeable) {}

    int boundToEnum(String path) throws IOException {
      InputStream in = new FileInputStream(path);
      try {
        return in.read();
      } finally {
        release(in);
      }
    }
  }

  int storedThenReplaced(String key, String first, String second) throws IOException {
    InputStream in = new FileInputStream(first);
    kept.put(key, in);
    in = new FileInputStream(second);
    return in.read();
  }

  int replacedInsideTry(String first, String second) throws IOException {
    InputStream in = new FileInputStream(first);
    try {
      if (in.read() < 0) {
        in = new FileInputStream(second);
      }
      return in.read();
    } finally {
      release(in);
    }
  }

  int scopedThenRemoved(String path) throws IOException {
    InputStream in = new FileInputStream(path);
    current.set(in);
    try {
      return in.read();
    } finally {
      current.remove();
    }
  }

  int putThenRemoved(String key, String path) throws IOException {
    InputStream in = new FileInputStream(path);
    kept.put(key, in);
    try {
      return in.read();
    } finally {
      kept.remove(key);
    }
  }

  void manifestOnly(String path) throws IOException {
    InputStream in = new FileInputStream(path);
    manifest = new Manifest(in);
  }

  int secondCloser(String source, String target) throws IOException {
    InputStream in = null;
    OutputStream out = null;
    try {
      in = new FileInputStream(source);
      out = new java.io.FileOutputStream(target);
      out.write(in.read());
      return 0;
    } finally {
      release(out);
      release(in);
    }
  }

  int flushedBeforeRelease(String path, OutputStream sink) throws IOException {
    InputStream in = new FileInputStream(path);
    try {
      return in.read();
    } finally {
      sink.flush();
      release(in);
    }
  }

  int spiedFile(String path) throws IOException {
    InputStream in = Mockito.spy(new FileInputStream(path));
    return in.read();
  }

  int takenThenDropped(String key) throws IOException {
    InputStream in = kept.get(key);
    kept.remove(key);
    return in.read();
  }

  int unboundAfterTake() throws IOException {
    InputStream in = current.get();
    current.remove();
    return in.read();
  }

  private static native SessionFactory buildFactory();

  private static SessionFactory getSessionFactory() {
    return buildFactory();
  }

  void ownFactory() {
    SessionFactory factory = getSessionFactory();
    use(factory);
  }

  private static void use(Object value) {}

  int pairThenTry(String first, String second) throws IOException {
    InputStream x = new FileInputStream(first), y = new FileInputStream(second);
    try {
      return x.read() + y.read();
    } finally {
      release(x);
    }
  }

  int pairThenStore(String first, String second) throws IOException {
    InputStream x = new FileInputStream(first), y = new FileInputStream(second);
    spare.add(x);
    return y.read();
  }

  int zipOverTry(String path) throws IOException {
    try (InputStream raw = new FileInputStream(path)) {
      ZipInputStream unpacking = new ZipInputStream(raw);
      return unpacking.getNextEntry() == null ? 0 : 1;
    }
  }

  int zipOverCaller(InputStream raw) throws IOException {
    BufferedInputStream buffered = new BufferedInputStream(raw);
    ZipInputStream unpacking = new ZipInputStream(buffered);
    return unpacking.getNextEntry() == null ? 0 : 1;
  }

  int storedSometimes(String key, String path) throws IOException {
    InputStream in = new FileInputStream(path);
    int read = in.read();
    if (read > 0) {
      kept.put(key, in);
    }
    return read;
  }

  int storedOnFailure(String path) throws IOException {
    InputStream in = new FileInputStream(path);
    try {
      return in.read();
    } catch (IOException e) {
      spare.add(in);
      throw e;
    }
  }

  int closedInBranch(String path) throws IOException {
    InputStream in = new FileInputStream(path);
    if (in.available() > 0) {
      try {
        return in.read();
      } finally {
        release(in);
      }
    }
    return -1;
  }

  int storedByNested(String path) throws IOException {
    InputStream in = new FileInputStream(path);
    Runnable task = new Runnable() {
      @Override public void run() {
        InputStream in = System.in;
        kept.put("k", in);
      }
    };
    task.run();
    return in.read();
  }

  private static Connection connection(boolean fake, String url) throws SQLException {
    if (fake) {
      Connection c = mock(Connection.class);
      return c;
    }
    Connection c = DriverManager.getConnection(url);
    return c;
  }

  int realFromHelper(String url) throws SQLException {
    Connection conn = connection(false, url);
    return conn.getTransactionIsolation();
  }

  // The wrapper is closed in finally; PMD itself does not report the stream when the wrapper is a try resource.
  int headerCanThrow(String path) throws IOException {
    InputStream in = new FileInputStream(path);
    GZIPInputStream unzipped = new GZIPInputStream(in);
    try {
      return unzipped.read();
    } finally {
      unzipped.close();
    }
  }

  int charsetNameCanThrow(String path) throws IOException {
    InputStream in = new FileInputStream(path);
    InputStreamReader reader = new InputStreamReader(in, "UTF-8");
    try {
      return reader.read();
    } finally {
      reader.close();
    }
  }

  int inflaterOverTry(String path) throws IOException {
    try (InputStream raw = new FileInputStream(path)) {
      GZIPInputStream unzipped = new GZIPInputStream(raw);
      return unzipped.read();
    }
  }

  int charsetNameOverCaller(InputStream in) throws IOException {
    InputStreamReader namedReader = new InputStreamReader(in, "UTF-8");
    BufferedReader lines = new BufferedReader(namedReader);
    return lines.read();
  }

  int closedBesideLambda(String path) throws IOException {
    Runnable task = () -> {
      InputStream in = System.in;
      kept.put("k", in);
    };
    task.run();
    InputStream in = new FileInputStream(path);
    try {
      return in.read();
    } finally {
      release(in);
    }
  }

  // Remainder: closing the try's resource releases this chain, but only a wrapper directly over it is exempt.
  int nestedOverTry(String path) throws IOException {
    try (InputStream raw = new FileInputStream(path)) {
      BufferedReader lines = new BufferedReader(new InputStreamReader(raw));
      return lines.read();
    }
  }
}
