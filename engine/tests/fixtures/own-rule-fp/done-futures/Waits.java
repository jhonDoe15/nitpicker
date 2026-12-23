import java.util.concurrent.CompletableFuture;

class Waits {
  Object failed(CompletableFuture<String> f) {
    if (f.isCompletedExceptionally()) {
      return f.join();
    }
    return null;
  }

  Object done(CompletableFuture<String> f, boolean extra) {
    if (extra && f.isDone()) {
      return f.join();
    }
    return null;
  }

  Object early(CompletableFuture<String> f) {
    if (!f.isDone()) {
      return null;
    }
    return f.join();
  }

  Object either(CompletableFuture<String> f, boolean extra) {
    if (extra || f.isDone()) {
      return f.join();
    }
    return null;
  }

  Object pending(CompletableFuture<String> f) {
    if (!f.isDone()) {
      return f.join();
    }
    return null;
  }

  Object negated(CompletableFuture<String> f) {
    if (!f.isDone()) {
      log();
    } else {
      return f.join();
    }
    return f.join();
  }

  Object other(CompletableFuture<String> f, CompletableFuture<String> g) {
    if (f.isDone()) {
      return g.join();
    }
    return null;
  }

  Object replaced(CompletableFuture<String> f) {
    if (f.isDone()) {
      f = new CompletableFuture<>();
      return f.join();
    }
    return null;
  }

  void log() {}
}
