import java.util.List;

class BoundedAnonymous {
  abstract static class Box<T> {
    T held;

    T get() {
      return held;
    }

    abstract boolean test();
  }

  <T extends List<String>> Box<T> inherited() {
    return new Box<T>() {
      @Override
      boolean test() {
        return get().size() == 0 || held.size() == 0;
      }
    };
  }
}
