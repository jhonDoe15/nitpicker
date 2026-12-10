package p;

class Anon {
  void a() {
    class Task {}
    Object o = new Object() {
      private final Task inner = new Task();
    };
  }

  void b() {
    class Task {}
    Object o = new Object() {
      private final Task inner = new Task();
    };
  }

  void c() {
    class Job {}
    class Holder {
      Job job = new Job();
    }
  }

  void d() {
    class Job {}
    class Holder {
      Job job = new Job();
    }
  }
}
