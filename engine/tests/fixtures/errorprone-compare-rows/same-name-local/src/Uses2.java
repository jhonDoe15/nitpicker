package p;

class Uses2 {
  void a() {
    interface Service {}
    record Two(Service service) {}
  }

  record Service() {}

  void c(Service s) {}
}
