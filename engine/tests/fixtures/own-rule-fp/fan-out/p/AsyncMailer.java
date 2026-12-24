package p;

import java.util.concurrent.CompletableFuture;

class AsyncMailer {
  private final Mailer mailer;

  AsyncMailer(Mailer mailer) {
    this.mailer = mailer;
  }

  CompletableFuture<Integer> start(String address) {
    return CompletableFuture.supplyAsync(() -> mailer.send(address));
  }
}
