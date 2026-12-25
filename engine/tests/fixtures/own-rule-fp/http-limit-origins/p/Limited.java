package p;

import java.io.IOException;
import java.net.URI;
import java.net.http.HttpClient;
import java.net.http.HttpRequest;
import java.net.http.HttpResponse;
import java.net.http.HttpResponse.BodyHandlers;
import java.net.http.WebSocket;
import java.time.Duration;
import java.util.concurrent.CompletableFuture;
import java.util.concurrent.TimeUnit;
import java.util.function.UnaryOperator;
import reactor.core.publisher.Mono;

class LimitedAnswers {
  private final HttpClient http = HttpClient.newBuilder().connectTimeout(Duration.ofSeconds(1)).build();

  Mono<String> limitOnThePublisher(URI uri) {
    HttpRequest request = HttpRequest.newBuilder(uri).build();
    return Mono.fromFuture(http.sendAsync(request, BodyHandlers.ofString())).timeout(Duration.ofSeconds(5)).map(HttpResponse::body);
  }

  Mono<HttpResponse<String>> publisherForTheCaller(URI uri) {
    HttpRequest request = HttpRequest.newBuilder(uri).build();
    return Mono.fromFuture(http.sendAsync(request, BodyHandlers.ofString()));
  }

  String requestReplacedByAnother(URI uri, UnaryOperator<HttpRequest> before) throws IOException, InterruptedException {
    HttpRequest request = HttpRequest.newBuilder(uri).build();
    request = before.apply(request);
    return http.send(request, BodyHandlers.ofString()).body();
  }
}

class LocalClients {
  String localClient(URI uri) throws IOException, InterruptedException {
    HttpClient http = HttpClient.newHttpClient();
    HttpRequest request = HttpRequest.newBuilder(uri).timeout(Duration.ofSeconds(5)).build();
    return http.send(request, BodyHandlers.ofString()).body();
  }

  String clientInTheCall(URI uri) throws IOException, InterruptedException {
    HttpRequest request = HttpRequest.newBuilder(uri).timeout(Duration.ofSeconds(5)).build();
    return HttpClient.newHttpClient().send(request, BodyHandlers.ofString()).body();
  }

  CompletableFuture<HttpResponse<String>> answerForTheCaller(URI uri) {
    HttpClient http = HttpClient.newBuilder().version(HttpClient.Version.HTTP_2).build();
    return http.sendAsync(HttpRequest.newBuilder(uri).build(), BodyHandlers.ofString());
  }

  WebSocket socket(URI uri, WebSocket.Listener listener) throws Exception {
    return HttpClient.newHttpClient().newWebSocketBuilder().connectTimeout(Duration.ofSeconds(2))
        .buildAsync(uri, listener).get(3, TimeUnit.SECONDS);
  }
}

class RequestsThroughHelpers {
  protected HttpClient http = HttpClient.newHttpClient();

  String load(URI uri) throws IOException, InterruptedException {
    return exchange(get(uri));
  }

  String store(URI uri, String text) throws IOException, InterruptedException {
    HttpClient client = http;
    HttpRequest.Builder builder = request(uri).PUT(HttpRequest.BodyPublishers.ofString(text));
    return client.send(builder.build(), BodyHandlers.ofString()).body();
  }

  private HttpRequest get(URI uri) {
    return request(uri).GET().build();
  }

  private HttpRequest.Builder request(URI uri) {
    return HttpRequest.newBuilder(uri).timeout(Duration.ofSeconds(5));
  }

  private String exchange(HttpRequest request) throws IOException, InterruptedException {
    return http.send(request, BodyHandlers.ofString()).body();
  }
}

class AnswersOneStepLater {
  private final HttpClient http = HttpClient.newBuilder().connectTimeout(Duration.ofSeconds(1)).build();

  String limitOnALaterStep(URI uri) throws Exception {
    HttpRequest request = HttpRequest.newBuilder(uri).build();
    CompletableFuture<HttpResponse<String>> answer = http.sendAsync(request, BodyHandlers.ofString());
    CompletableFuture<String> body = answer.thenApply(HttpResponse::body);
    return body.get(5, TimeUnit.SECONDS);
  }

  CompletableFuture<HttpResponse<String>> answerInAConditional(URI uri, boolean ask) {
    HttpRequest request = HttpRequest.newBuilder(uri).build();
    return ask ? http.sendAsync(request, BodyHandlers.ofString()) : null;
  }

  String requestAlsoPrinted(URI uri) throws Exception {
    HttpRequest request = HttpRequest.newBuilder(uri).build();
    System.out.println(request);
    return http.sendAsync(request, BodyHandlers.ofString()).get(5, TimeUnit.SECONDS).body();
  }

  CompletableFuture<Boolean> requestReadInALaterStep(URI uri) {
    HttpRequest request = HttpRequest.newBuilder(uri).build();
    return http.sendAsync(request, BodyHandlers.ofString()).thenApply(answer -> same(request, answer));
  }

  String sentByAMethodWithALimit(URI uri) throws Exception {
    HttpRequest request = HttpRequest.newBuilder(uri).build();
    return withinFiveSeconds(request);
  }

  String sentAsALimitedCopy(URI uri) throws IOException, InterruptedException {
    HttpRequest request = HttpRequest.newBuilder(uri).build();
    HttpRequest limited = HttpRequest.newBuilder(request, (name, value) -> true).timeout(Duration.ofSeconds(5)).build();
    return http.send(limited, BodyHandlers.ofString()).body();
  }

  private boolean same(HttpRequest request, HttpResponse<String> answer) {
    return request.uri().equals(answer.uri());
  }

  private String withinFiveSeconds(HttpRequest request) throws Exception {
    return http.sendAsync(request, BodyHandlers.ofString()).get(5, TimeUnit.SECONDS).body();
  }
}
