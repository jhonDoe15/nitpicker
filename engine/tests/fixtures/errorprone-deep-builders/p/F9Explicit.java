package p;

class F9Explicit {
  static final Gen<String, Integer> EXPLICIT = new Gen.Builder<String, Integer>().put("a", 1).put("b", 2).put("c", 3).put("d", 4).put("e", 5).build();
}
