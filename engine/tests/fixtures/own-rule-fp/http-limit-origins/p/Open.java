package p;

import java.io.IOException;
import java.net.URI;
import java.net.http.HttpClient;
import java.net.http.HttpRequest;
import java.net.http.HttpResponse.BodyHandlers;
import java.time.Duration;
import reactor.core.publisher.Mono;

class OpenThroughAHelper {
  private final HttpClient http = HttpClient.newHttpClient();

  String load(URI uri) throws IOException, InterruptedException {
    return exchange(HttpRequest.newBuilder(uri).timeout(Duration.ofSeconds(5)).build());
  }

  String check(URI uri) throws IOException, InterruptedException {
    return exchange(HttpRequest.newBuilder(uri).build());
  }

  private String exchange(HttpRequest request) throws IOException, InterruptedException {
    return http.send(request, BodyHandlers.ofString()).body();
  }
}

class OpenAnswers {
  private final HttpClient http = HttpClient.newBuilder().connectTimeout(Duration.ofSeconds(1)).build();

  String blockedPublisher(URI uri) {
    HttpRequest request = HttpRequest.newBuilder(uri).build();
    return Mono.fromFuture(http.sendAsync(request, BodyHandlers.ofString())).block().body();
  }

  String alsoSentWithoutALimit(URI uri) throws IOException, InterruptedException {
    HttpRequest request = HttpRequest.newBuilder(uri).build();
    http.sendAsync(request, BodyHandlers.ofString()).orTimeout(5, java.util.concurrent.TimeUnit.SECONDS);
    return http.send(request, BodyHandlers.ofString()).body();
  }

  String clientInTheCall(URI uri) throws IOException, InterruptedException {
    return HttpClient.newHttpClient().send(HttpRequest.newBuilder(uri).build(), BodyHandlers.ofString()).body();
  }
}
