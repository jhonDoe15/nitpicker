package store;

public interface Storage {
  String read(String key);

  void write(String key, String value);

  void flush();
}
