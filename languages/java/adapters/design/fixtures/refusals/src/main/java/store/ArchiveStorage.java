package store;

public class ArchiveStorage implements Storage {
  public String read(String key) {
    return key;
  }

  public void write(String key, String value) {
    throw new UnsupportedOperationException("read only");
  }

  public void flush() {}
}
