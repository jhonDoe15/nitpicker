package t;

import java.util.List;

public class Voids {
  interface Store {
    void drop(String key);

    int count();
  }

  void run(Store store, StringBuilder text, List<String> names) {
    store.drop("x");
    store.count();
    names.clear();
    text.append(1);
    System.out.println("x");
    helper();
    Runnable later = this::helper;
  }

  void helper() {}
}
