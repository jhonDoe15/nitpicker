package p;

import java.util.concurrent.Semaphore;

class PoliteMailer {
  private final Semaphore free = new Semaphore(8);
  private final Mailer mailer;

  PoliteMailer(Mailer mailer) {
    this.mailer = mailer;
  }

  void send(String address) {
    free.acquireUninterruptibly();
    try {
      mailer.send(address);
    } finally {
      free.release();
    }
  }
}
