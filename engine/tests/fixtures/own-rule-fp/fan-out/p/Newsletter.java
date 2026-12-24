package p;

import java.util.ArrayList;
import java.util.List;
import java.util.concurrent.CompletableFuture;
import java.util.concurrent.ExecutionException;
import java.util.concurrent.ExecutorService;
import java.util.concurrent.Executors;
import java.util.concurrent.Future;
import org.springframework.web.reactive.function.client.WebClient;
import software.amazon.awssdk.services.s3.S3AsyncClient;

class Newsletter {
  private final ExecutorService open = Executors.newCachedThreadPool();
  private final ExecutorService eight = Executors.newFixedThreadPool(8);
  private final Mailer mailer;
  private final PoliteMailer polite;
  private final AsyncMailer async;
  private final Templates templates;
  private final Sender sender;
  private final S3AsyncClient s3;
  private final WebClient web;

  Newsletter(Mailer mailer, AsyncMailer async, Sender sender, S3AsyncClient s3, WebClient web) {
    this.mailer = mailer;
    this.polite = new PoliteMailer(mailer);
    this.async = async;
    this.templates = new Templates();
    this.sender = sender;
    this.s3 = s3;
    this.web = web;
  }

  void taskPerAddress(List<String> addresses) {
    List<CompletableFuture<Integer>> sent =
        addresses.stream().map(address -> CompletableFuture.supplyAsync(() -> mailer.send(address), open)).toList();
    CompletableFuture.allOf(sent.toArray(CompletableFuture[]::new)).join();
  }

  void virtualThreadPerAddress(List<String> addresses) throws InterruptedException, ExecutionException {
    try (ExecutorService workers = Executors.newVirtualThreadPerTaskExecutor()) {
      List<Future<Integer>> sent = new ArrayList<>();
      for (String address : addresses) {
        sent.add(workers.submit(() -> mailer.send(address)));
      }
      for (Future<Integer> answer : sent) {
        answer.get();
      }
    }
  }

  void startedAndForgotten(List<String> addresses) {
    addresses.forEach(address -> Thread.startVirtualThread(() -> mailer.send(address)));
  }

  void startedInTheOtherClass(List<String> addresses) {
    for (String address : addresses) {
      async.start(address);
    }
  }

  void referenceToTheOtherClass(List<String> addresses) {
    addresses.forEach(async::start);
  }

  void callsOfAnAsyncClient(List<String> keys) {
    List<CompletableFuture<String>> deleted = new ArrayList<>();
    for (String key : keys) {
      deleted.add(s3.deleteObject(key));
    }
    CompletableFuture.allOf(deleted.toArray(CompletableFuture[]::new)).join();
  }

  void subscribedPerItem(List<String> skus) {
    for (String sku : skus) {
      web.post().uri("/prices/{sku}", sku).retrieve().toBodilessEntity().subscribe();
    }
  }

  void onEightThreads(List<String> addresses) {
    addresses.forEach(address -> eight.execute(() -> mailer.send(address)));
  }

  void limitInTheOtherClass(List<String> addresses) {
    addresses.forEach(address -> open.execute(() -> polite.send(address)));
  }

  void localWork(List<String> addresses) {
    addresses.forEach(address -> open.execute(() -> templates.fill(address)));
  }

  void onlyAnInterface(List<String> addresses) {
    addresses.forEach(address -> open.execute(() -> sender.send(address)));
  }

  void twoAddresses(String first, String second) {
    List.of(first, second).forEach(address -> open.execute(() -> mailer.send(address)));
  }

  void eightAtATime(List<String> addresses) {
    List<CompletableFuture<Integer>> waiting = new ArrayList<>();
    for (String address : addresses) {
      waiting.add(async.start(address));
      if (waiting.size() == 8) {
        CompletableFuture.allOf(waiting.toArray(CompletableFuture[]::new)).join();
        waiting.clear();
      }
    }
  }

  void oneCallAtATime(List<String> keys) {
    for (String key : keys) {
      s3.deleteObject(key).join();
    }
  }
}
