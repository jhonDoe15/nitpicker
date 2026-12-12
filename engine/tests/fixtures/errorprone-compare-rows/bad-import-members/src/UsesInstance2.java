package p;

import static q.Comparators.INSTANCE;

import java.util.Comparator;

class UsesInstance2 {
  Comparator<String> run() {
    return INSTANCE;
  }
}
