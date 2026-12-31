package p;

import java.util.*;
class Placed {
  List raw; List[] raws; boolean b;
  List<String> one() { return (raw); }
  List<String> two() {
    return ((raw));
  }
  List<String> broken() {
    return (
        (
            raw));
  }
  void decl() { List<String> a = (raw); List<String> c = b ? (raw) : null; }
  java.util.function.Supplier<List<String>> s1 = () -> raw;
  java.util.function.Supplier<List<String>> s2 = () -> (raw);
  java.util.function.Supplier<List<String>> s3 = () -> { return raw; };
  java.util.function.Supplier<List<String>> s4 = () ->
      b ? raw : null;
  java.util.function.Function<List, List<String>> s5 = x -> x;
  int sw(int i) { switch (i) { case 1 -> raw.size(); case 2 -> raw.clear(); default -> {} } return 0; }
  List<String> sx(int i) { List<String> v = switch (i) { case 1 -> raw; case 2 -> { yield raw; } default -> null; }; return v; }
  List<String> sy(int i) { return switch (i) { case 1 -> (raw); default -> null; }; }
  void fe() {
    for (List<String> x : raws) {}
    for (List<?> y : raws) {}
    for (List z : raws) {}
    for (var w : raws) {}
    for (Object o : raws) {}
    for (List<String> x : (raws)) {}
  }
  void fe2(List<List> ll, Iterable<List> it) {
    for (List<String> x : ll) {}
    for (List<String> x : it) {}
  }
}
