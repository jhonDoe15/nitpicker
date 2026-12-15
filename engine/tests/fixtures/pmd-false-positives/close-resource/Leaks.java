import static org.mockito.Mockito.spy;

import java.io.BufferedInputStream;
import java.io.ByteArrayInputStream;
import java.io.DataInputStream;
import java.io.Closeable;
import java.io.FileInputStream;
import java.io.IOException;
import java.io.InputStream;
import java.io.InputStreamReader;
import java.io.PushbackInputStream;
import java.io.Reader;
import java.io.SequenceInputStream;
import java.net.ServerSocket;
import java.net.Socket;
import java.sql.Connection;
import java.sql.DriverManager;
import java.sql.SQLException;
import java.util.ArrayList;
import java.util.List;
import java.util.Map;
import java.util.function.Supplier;
import org.hibernate.SessionFactory;

// The nearest real leaks to the shapes Owners.java lets through: every local here is opened by its method and
// nothing closes it, so each one stays reported. The exception is `cycle`, which only checks that the engine
// finishes: PMD does not report its `in`, and `peek` wraps a wrapper of the caller's stream, which is exempt.
class Leaks {
  final List<Reader> pool = new ArrayList<>();
  final Map<String, Reader> open = new java.util.HashMap<>();
  Supplier<Reader> readers;
  Reader installed;
  boolean shared;

  static class Holder {
    Holder(Reader reader) {}
  }

  static class Chain implements Closeable {
    Chain() {}
    Chain(Reader reader) {}
    Chain self() { return this; }
    Chain copy() { return new Chain(); }
    @Override public void close() {}
  }

  static final class Repo {
    Repo open() { return this; }
  }

  interface Store {
    InputStream open();
  }

  static class Track {
    static void track(Closeable closeable) {}
  }

  Reader file(String name) throws IOException { return new InputStreamReader(new FileInputStream(name)); }
  void use(Object value) {}
  String lookup(Connection connection) { return ""; }
  SessionFactory buildFactory() { return null; }

  Connection mock(Class<?> type) throws SQLException { return DriverManager.getConnection("jdbc:x"); }
  Connection spy(Class<?> type) throws SQLException { return DriverManager.getConnection("jdbc:y"); }

  protected Connection fakeConnection() { return org.mockito.Mockito.mock(Connection.class); }

  void notMocks() throws SQLException {
    Connection own = mock(Connection.class);
    Connection overridable = fakeConnection();
    Connection spied = spy(Connection.class);
    use(own); use(overridable); use(spied);
  }

  void notBorrowed(int index) throws IOException {
    Reader taken = pool.remove(index);
    Reader polled = open.remove("k");
    Reader supplied = readers.get();
    List<Reader> scratch = new ArrayList<>();
    scratch.add(file("a"));
    Reader fromLocal = scratch.get(0);
    Reader moved = installed;
    installed = null;
    SessionFactory built = buildFactory();
    use(taken); use(polled); use(supplied); use(fromLocal); use(moved); use(built);
  }

  void notHandedOff(String name) throws IOException {
    List<Reader> scratch = new ArrayList<>();
    Reader listed = file(name);
    scratch.add(listed);
    Reader wrapped = file(name);
    Holder holder = new Holder(wrapped);
    use(holder); use(scratch);
  }

  void notClosedInFinally(String name) throws IOException {
    Reader a = null;
    Reader b = null;
    Reader c = null;
    try {
      a = file(name);
      b = file(name);
      c = file(name);
    } finally {
      maybeShut(a, false);
      overridableShut(b);
      Track.track(c);
    }
  }

  static void maybeShut(Closeable closeable, boolean really) throws IOException {
    if (really) {
      closeable.close();
    }
  }

  protected void overridableShut(Closeable closeable) throws IOException {
    closeable.close();
  }

  void notFluent(Chain chain) {
    Chain same = chain.self();
    Chain fresh = chain.copy();
    use(same); use(fresh);
  }

  void notInMemory(byte[] bytes, String name) throws IOException {
    InputStream mixed = new SequenceInputStream(new ByteArrayInputStream(bytes), new FileInputStream(name));
    InputStream swapped = new ByteArrayInputStream(bytes);
    swapped = new FileInputStream(name);
    Reader text = new InputStreamReader(swapped);
    use(mixed); use(text);
  }

  void notCallerStream(String path) throws IOException {
    FileInputStream raw = new FileInputStream(path);
    Reader wrapped = new InputStreamReader(raw);
    use(wrapped);
  }

  void notTryManaged(String name) throws IOException, SQLException {
    try (Connection connection = DriverManager.getConnection(name)) {
      Reader opened = file(lookup(connection));
      use(opened);
    }
  }

  void notOwnedByTheTry(int port, String name) throws IOException {
    try (ServerSocket server = new ServerSocket(port)) {
      Socket client = accept(server);
      use(client);
    }
    try (Reader reader = file(name)) {
      Chain wrapped = new Chain(reader);
      use(wrapped);
    }
  }

  static Socket accept(ServerSocket server) throws IOException { return server.accept(); }

  void notClosedOnEveryPath(String name) throws IOException {
    InputStream in = null;
    try {
      in = new FileInputStream(name);
      in.read();
    } finally {
      release(in);
    }
  }

  private void release(Closeable closeable) throws IOException {
    if (shared) {
      return;
    }
    closeable.close();
  }

  void notSelfReturning(Store store, String name) throws IOException {
    InputStream in = store.open();
    var inferred = new FileInputStream(name);
    use(in); use(inferred);
  }

  // Two wrappers that name each other through an anonymous class's local: the engine must finish.
  void cycle(InputStream raw) throws IOException {
    InputStream in = new BufferedInputStream(raw);
    InputStream peek = new PushbackInputStream(in);
    Object task = new Object() {
      int call() throws IOException {
        InputStream raw = new DataInputStream(in);
        return raw.read();
      }
    };
    peek.read();
    use(task);
  }
}
