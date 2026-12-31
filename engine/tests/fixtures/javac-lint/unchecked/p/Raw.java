package p;

import java.util.*;

class Raw {
  interface F<T> { List<T> get(); }
  List raw;
  void f(boolean b, List[] all) {
    F made = () -> raw;
    for (List<String> x : b ? all : all) {}
  }
}
