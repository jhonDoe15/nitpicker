package store;

public class SnapshotStorage implements Storage {
  public String read(String key) {
    return key;
  }

  public void write(String key, String value) {
    throw new java.lang.UnsupportedOperationException();
  }

  public void flush() {}
}
