import java.io.Closeable;
import java.io.IOException;
import java.io.InputStream;
class Twr {
  Closeable shared;
  Closeable producer;
  static Closeable make() { return null; }
  static InputStream open() { return null; }
  void read(InputStream in) {}
  void loop() {}
  void flushPending() {}
  int owned(boolean f) throws IOException {
    Closeable a = f ? make() : this.shared;
    try { return 1; }
    finally { if (a != this.shared) a.close(); }
  }
  void field() throws IOException {
    try { loop(); }
    finally { flushPending(); this.producer.close(); }
  }
  void bareField() throws IOException {
    try { loop(); }
    finally { producer.close(); }
  }
  void local() throws IOException {
    InputStream in = open();
    try { read(in); } finally { in.close(); }
  }
  void nullChecked() throws IOException {
    InputStream in = open();
    try { read(in); } finally { if (in != null) in.close(); }
  }
  void quiet() {
    InputStream in = open();
    try { read(in); } finally { try { in.close(); } catch (IOException e) { flushPending(); } }
  }
  void param(InputStream in) throws IOException {
    try { read(in); } finally { in.close(); }
  }
  void afterCleanup() throws IOException {
    InputStream in = open();
    try { read(in); } finally { flushPending(); in.close(); }
  }
}
