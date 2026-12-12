package p;

class Two {
  void a() {
    class Task {}
    new Task();
  }

  void b() {
    class Task {}
    Task t = new Task();
  }
}
