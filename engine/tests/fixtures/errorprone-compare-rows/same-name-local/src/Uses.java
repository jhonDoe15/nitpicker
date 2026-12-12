package p;

import q.Task;

class Uses {
  void a(Task task) {
    task.name();
  }

  void b() {
    class Task {
      int x;
    }
    Task local = new Task();
    local.x = 1;
  }
}
