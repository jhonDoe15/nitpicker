import com.google.common.collect.Multimap;
import com.google.common.collect.SetMultimap;
import com.google.common.collect.Table;
import java.util.ArrayList;
import java.util.List;
import java.util.Map;
import java.util.function.Supplier;

public class S43RncPlaces {
  List<String> list(int n) {
    if (n > 0) {
      return null;
    }
    return new ArrayList<>();
  }

  Map<String, String> map() {
    return null;
  }

  Multimap<String, String> multimap() {
    return null;
  }

  SetMultimap<String, String> setMultimap() {
    return null;
  }

  Table<String, String, String> table() {
    return null;
  }

  ArrayList<String> arrayList() {
    return null;
  }

  java.util.Set<String> qualified() {
    return null;
  }

  List<String> tryFinally() {
    try {
      return null;
    } finally {
      System.out.println();
    }
  }

  List<String> inCatch() {
    try {
      return new ArrayList<>();
    } catch (RuntimeException e) {
      return null;
    }
  }

  List<String> inFinally() {
    try {
      return new ArrayList<>();
    } finally {
      if (System.nanoTime() > 0) {
        return null;
      }
    }
  }

  List<String> inSwitch(int n) {
    switch (n) {
      case 1:
        return null;
      default:
        return new ArrayList<>();
    }
  }

  List<String> inArrowSwitch(int n) {
    switch (n) {
      case 1 -> {
        return null;
      }
      default -> {
        return new ArrayList<>();
      }
    }
  }

  List<String> labeled() {
    done:
    {
      return null;
    }
  }

  List<String> loops(int n) {
    for (int i = 0; i < n; i++) {
      return null;
    }
    while (n > 0) {
      return null;
    }
    synchronized (this) {
      return null;
    }
  }

  List<String> parenthesized() {
    return (null);
  }

  List<String> conditional(boolean b) {
    return b ? null : new ArrayList<>();
  }

  List<String> inLambda() {
    Supplier<List<String>> supplier = () -> {
      return null;
    };
    return supplier.get();
  }

  List<String> anonymous() {
    Object o =
        new Object() {
          List<String> inner() {
            return null;
          }

          Object other() {
            return null;
          }
        };
    return new ArrayList<>();
  }

  Object notACollection() {
    return null;
  }

  String text() {
    return null;
  }

  List<String>[] array() {
    return null;
  }

  int[] ints() {
    return null;
  }

  S43RncPlaces() {
    if (System.nanoTime() > 0) {
      return;
    }
  }
}
