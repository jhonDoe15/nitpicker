package store;

public class MemoryStorage implements Storage {
  private String last;

  public String read(String key) {
    return last;
  }

  public void write(String key, String value) {
    last = value;
  }

  public void flush() {
    throw new UnsupportedOperationException();
  }
}
