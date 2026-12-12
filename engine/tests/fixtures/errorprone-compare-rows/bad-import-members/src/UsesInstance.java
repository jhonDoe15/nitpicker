package p;

import static q.Comparators.INSTANCE;

class UsesInstance {
  int run() {
    return INSTANCE.compare("a", "b");
  }
}
