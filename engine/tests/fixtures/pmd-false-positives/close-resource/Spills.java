import java.io.BufferedInputStream;
import java.io.BufferedOutputStream;
import java.io.BufferedReader;
import java.io.BufferedWriter;
import java.io.Closeable;
import java.io.FileInputStream;
import java.io.FileOutputStream;
import java.io.FileReader;
import java.io.IOException;
import java.io.InputStream;
import java.io.InputStreamReader;
import java.io.OutputStream;
import java.io.OutputStreamWriter;
import java.io.Reader;
import java.io.SequenceInputStream;
import java.io.Writer;
import java.util.Map;
import java.util.concurrent.ConcurrentMap;
import java.util.zip.GZIPOutputStream;

// Leaks next to the shapes Owners.java lets through, one per guard: a local reassigned after a borrowed start, a
// closer called only on some paths or after a call that can throw, a map method that may not store, an output-side
// wrapper whose buffer or trailer is lost, a closeable wrapper that ignores what it wraps, a wrapper chain with a
// file mixed in, and a try resource shadowed inside an anonymous class. Each local here stays reported.
class Spills {
  private InputStream spare;
  private ConcurrentMap<String, InputStream> cache;

  interface Task {
    int run(String path) throws IOException;
  }

  static final class Tally implements Closeable {
    Tally(InputStream source) {}
    int count() { return 0; }
    @Override public void close() {}
  }

  InputStream open(String path) throws IOException { return new FileInputStream(path); }

  int fieldThenFile(String path) throws IOException {
    InputStream in = spare;
    if (path != null) {
      in = new FileInputStream(path);
    }
    return in.read();
  }

  int mapThenFile(Map<String, InputStream> streams, String path) throws IOException {
    InputStream in = streams.get(path);
    if (in == null) {
      in = new FileInputStream(path);
    }
    return in.read();
  }

  int closedOnFailureOnly(String path) throws IOException {
    boolean ok = false;
    InputStream in = new FileInputStream(path);
    try {
      int read = in.read();
      ok = true;
      return read;
    } finally {
      if (!ok) {
        shutNow(in);
      }
    }
  }

  private static void shutNow(Closeable closeable) throws IOException {
    closeable.close();
  }

  void flushedFirst(String name, byte[] data) throws IOException {
    OutputStream out = null;
    try {
      out = new FileOutputStream(name);
      out.write(data);
    } finally {
      finish(out);
    }
  }

  private static void finish(OutputStream stream) throws IOException {
    stream.flush();
    stream.close();
  }

  InputStream raced(String key, String path) throws IOException {
    InputStream in = new FileInputStream(path);
    InputStream previous = cache.putIfAbsent(key, in);
    return previous != null ? previous : cache.get(key);
  }

  void outputWrappers(String name, byte[] data) throws IOException {
    try (OutputStream out = new FileOutputStream(name)) {
      GZIPOutputStream zipped = new GZIPOutputStream(out);
      zipped.write(data);
    }
    try (OutputStream out = new FileOutputStream(name)) {
      BufferedOutputStream buffered = new BufferedOutputStream(out);
      buffered.write(data);
    }
  }

  void spillText(OutputStream sink, String text) throws IOException {
    Writer writer = new OutputStreamWriter(sink, "UTF-8");
    BufferedWriter buffered = new BufferedWriter(writer);
    buffered.write(text);
  }

  int tallied(String path) throws IOException {
    InputStream raw = new FileInputStream(path);
    Tally tally = new Tally(raw);
    try {
      return tally.count();
    } finally {
      tally.close();
    }
  }

  int mixed(InputStream in, String name) throws IOException {
    InputStream extra = new FileInputStream(name);
    InputStream both = new SequenceInputStream(in, extra);
    Reader text = new InputStreamReader(both);
    return text.read();
  }

  void swappedWrapper(String name, String other) throws IOException {
    try (Reader reader = new FileReader(name)) {
      BufferedReader lines = new BufferedReader(reader);
      lines.readLine();
      lines = new BufferedReader(new FileReader(other));
      lines.readLine();
    }
  }

  Task hiddenByName(String name) throws IOException {
    try (InputStream in = open(name)) {
      return new Task() {
        @Override public int run(String path) throws IOException {
          InputStream in = new FileInputStream(path);
          BufferedInputStream buffered = new BufferedInputStream(in);
          return buffered.read();
        }
      };
    }
  }
}
