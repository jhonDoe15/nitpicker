import static org.mockito.Mockito.mock;

import com.google.gson.stream.JsonWriter;
import io.prometheus.client.Histogram;
import java.io.ByteArrayInputStream;
import java.io.Closeable;
import java.io.FileInputStream;
import java.io.IOException;
import java.io.InputStream;
import java.io.InputStreamReader;
import java.io.Reader;
import java.lang.reflect.Field;
import java.sql.Connection;
import java.sql.DriverManager;
import java.sql.SQLException;
import java.sql.Statement;
import java.util.List;
import java.util.Map;
import org.apache.logging.log4j.LogManager;
import org.hibernate.Session;
import org.hibernate.SessionFactory;
import org.mockito.Mockito;

class Owners {
  static Field HANDLE;
  final ThreadLocal<Reader> current = new ThreadLocal<>();
  final Map<String, Reader> open = new java.util.HashMap<>();
  final List<Reader> pool = new java.util.ArrayList<>();
  Reader installed;
  Pipe installedPipe;
  Holder held;
  Histogram latency;
  Pipe source;

  interface Ctx extends AutoCloseable {}

  static class Io {
    static void release(Closeable closeable) {}
  }

  static class Holder {
    Holder(Reader reader) {}
  }

  static final class Pipe implements Closeable {
    Pipe(AutoCloseable inner) {}
    Pipe self() { return this; }
    Pipe next() { return this; }
    Reader branch() { return null; }
    @Override public void close() {}
  }

  Reader file(String name) throws IOException { return new InputStreamReader(new FileInputStream(name)); }
  void use(Object value) {}
  void work() {}

  private Connection fakeConnection() {
    Connection connection = Mockito.mock(Connection.class);
    return connection;
  }

  void mocks() throws SQLException {
    Connection a = mock(Connection.class);
    Statement b = Mockito.mock(Statement.class);
    Reader c = Mockito.spy(new java.io.StringReader("x"));
    Connection d = fakeConnection();
    use(a); use(b); use(c); use(d);
  }

  void notMocks() throws SQLException {
    Connection opened = DriverManager.getConnection("jdbc:x");
    use(opened);
  }

  void borrowed(Object transaction) throws Exception {
    Session session = (Session) HANDLE.get(transaction);
    Reader local = current.get();
    Reader mapped = open.get("k");
    Reader field = installed;
    use(session); use(local); use(mapped); use(field);
  }

  void notBorrowed(String name) throws IOException {
    Reader fresh = file(name);
    use(fresh);
  }

  void handedOff(String name) throws IOException {
    Reader a = file(name);
    current.set(a);
    Reader b = file(name);
    open.put(name, b);
    Reader c = file(name);
    pool.add(c);
    Reader d = file(name);
    held = new Holder(d);
    Reader e = file(name);
    Pipe pipe = new Pipe(e);
    pipe.close();
  }

  Holder returnedHolder(String name) throws IOException {
    Reader reader = file(name);
    return new Holder(reader);
  }

  void notHandedOff(String name) throws IOException {
    Reader a = file(name);
    use(a);
    Reader b = file(name);
    new Holder(b);
  }

  void closedByHelper(String name) throws IOException {
    Reader a = null;
    Reader b = null;
    try {
      a = file(name);
      b = file(name);
      work();
    } finally {
      shut(a, "a");
      Io.release(b);
    }
  }

  void notClosedByHelper(String name) throws IOException {
    Reader a = null;
    try {
      a = file(name);
      work();
    } finally {
      use(a);
      keep(a, "a");
    }
  }

  static void shut(Closeable closeable, String label) {
    if (closeable != null) {
      try {
        closeable.close();
      } catch (IOException e) {
        throw new IllegalStateException(label, e);
      }
    }
  }

  static void keep(Closeable closeable, String label) {}


  double timed() {
    Histogram.Timer timer = latency.startTimer();
    try {
      work();
    } finally {
      timer.observeDuration();
    }
    Histogram.Timer untimed = latency.startTimer();
    work();
    return untimed.observeDuration();
  }

  void globals(Session session) throws Exception {
    Ctx context = (Ctx) LogManager.getContext(false);
    SessionFactory factory = session.getSessionFactory();
    use(context); use(factory);
  }

  void wrappers(byte[] bytes, String name) throws IOException, SQLException {
    ByteArrayInputStream buffer = new ByteArrayInputStream(bytes);
    Reader text = new InputStreamReader(buffer);
    Pipe memory = new Pipe(text);
    FileInputStream file = new FileInputStream(name);
    Reader content = new InputStreamReader(file);
    Pipe disk = new Pipe(content);
    use(memory); use(disk);
    try (Connection connection = DriverManager.getConnection(name)) {
      Pipe managed = new Pipe(connection);
      Statement statement = connection.createStatement();
      use(managed); use(statement);
    }
  }

  void callerStream(InputStream in, Pipe outer, JsonWriter json) throws IOException {
    InputStreamReader reader = new InputStreamReader(in);
    Pipe pipe = new Pipe(reader);
    Pipe same = outer.self().next();
    Reader branched = outer.branch();
    JsonWriter written = json.beginObject().name("id").value(1L);
    use(pipe); use(same); use(branched); use(written);
  }

  Owners(String name) throws IOException {
    source = new Pipe(file(name));
    Pipe same = installedPipe;
    use(same);
  }

  void closeSource() {
    source.close();
  }

  void perCall() {
    Reader child = source.branch();
    use(child);
  }

  void inferred() {
    var names = java.util.Set.of(new Holder(null), new Holder(null), new Holder(null));
    var first = new elsewhere.Account(1L);
    var second = new elsewhere.Account(2L);
    var unresolved = java.util.Set.of(first, second, first);
    use(names); use(unresolved);
  }
}
