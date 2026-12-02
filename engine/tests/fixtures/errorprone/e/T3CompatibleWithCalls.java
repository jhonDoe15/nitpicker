package e;

import com.google.errorprone.annotations.CompatibleWith;
import java.util.ArrayList;
import java.util.List;

class T3CompatibleWithCalls {
  static class Box<K, V> {
    void put(@CompatibleWith("K") Object key, @CompatibleWith("V") Object value) {}

    void find(@CompatibleWith("K") Object... keys) {}

    <M> void unused(@CompatibleWith("M") Object value) {}
  }

  interface Source<T> {
    void has(@CompatibleWith("T") Object item);
  }

  static class Names implements Source<String> {
    @Override
    public void has(Object item) {}
  }

  static class Words<T> implements Source<T> {
    @Override
    public void has(Object item) {}
  }

  void direct(Box<String, Integer> box) {
    box.put("a", 1);
    box.put(1, "a");
    box.put(1L, 2);
    box.put("a", "b");
  }

  void varargs(Box<String, Integer> box) {
    box.find();
    box.find("a", "b");
    box.find("a", 2, "c");
    box.find(3);
  }

  void wildcard(Box<? extends Number, ? super String> box, Box<?, ?> any, Box<List<String>, Integer> lists) {
    box.put(1, "a");
    box.put("a", 1);
    any.put("a", 1);
    lists.put(new ArrayList<String>(), 1);
    lists.put(new ArrayList<Integer>(), 1);
  }

  @SuppressWarnings("rawtypes")
  void raw(Box raw) {
    raw.put("a", 1);
  }

  void primitive(Box<Long, Integer> box, int number, long wide) {
    box.put(number, number);
    box.put(wide, wide);
    box.put(1.5, 2);
  }

  void methodParameter(Box<String, Integer> box) {
    box.unused(1);
  }

  void interfaces(Source<String> source, Names names, Words<Integer> words) {
    source.has("a");
    source.has(1);
    names.has(1);
    words.has("a");
    words.has(2);
  }

  @SuppressWarnings("IncompatibleArgumentType")
  void suppressed(Box<String, Integer> box) {
    box.put(1, "a");
  }
}
