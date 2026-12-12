package demo.run;

import java.util.concurrent.ExecutorService;

class Tasks {
  void run(ExecutorService executor) {
    Runnable task = () -> {};
    executor.submit(task::run);
  }
}
