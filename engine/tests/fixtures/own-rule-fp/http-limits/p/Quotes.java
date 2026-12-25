package p;

import java.io.IOException;
import java.net.URI;
import java.net.http.HttpClient;
import java.net.http.HttpRequest;
import java.net.http.HttpResponse;
import java.net.http.HttpResponse.BodyHandlers;
import java.time.Duration;
import java.util.concurrent.CompletableFuture;
import java.util.concurrent.TimeUnit;

class Quotes {
  private static final URI BASE = URI.create("https://quotes.test/");
  private static final HttpClient HTTP = HttpClient.newBuilder().connectTimeout(Duration.ofSeconds(1)).build();

  String requestInAVariable(String symbol) throws IOException, InterruptedException {
    HttpRequest request = HttpRequest.newBuilder(BASE.resolve(symbol)).GET().build();
    return HTTP.send(request, BodyHandlers.ofString()).body();
  }

  String requestInAnArgument(String symbol) throws IOException, InterruptedException {
    return HTTP.send(HttpRequest.newBuilder(BASE.resolve(symbol)).build(), BodyHandlers.ofString()).body();
  }

  String builderKeptThenBuilt(String symbol) throws IOException, InterruptedException {
    HttpRequest.Builder builder = HttpRequest.newBuilder(BASE.resolve(symbol));
    builder.header("accept", "text/plain");
    return HTTP.send(builder.build(), BodyHandlers.ofString()).body();
  }

  String joinWithoutALimit(String symbol) {
    HttpRequest request = HttpRequest.newBuilder(BASE.resolve(symbol)).build();
    return HTTP.sendAsync(request, BodyHandlers.ofString()).join().body();
  }

  CompletableFuture<HttpResponse<String>> answerForTheCaller(String symbol) {
    HttpRequest request = HttpRequest.newBuilder(BASE.resolve(symbol)).build();
    return HTTP.sendAsync(request, BodyHandlers.ofString());
  }

  String requestWithALimit(String symbol) throws IOException, InterruptedException {
    HttpRequest request = HttpRequest.newBuilder(BASE.resolve(symbol)).timeout(Duration.ofSeconds(5)).build();
    return HTTP.send(request, BodyHandlers.ofString()).body();
  }

  String builderLimitedByAHelper(String symbol) throws IOException, InterruptedException {
    HttpRequest request = limited(HttpRequest.newBuilder(BASE.resolve(symbol))).build();
    return HTTP.send(request, BodyHandlers.ofString()).body();
  }

  CompletableFuture<String> answerWithinFiveSeconds(String symbol) {
    HttpRequest request = HttpRequest.newBuilder(BASE.resolve(symbol)).build();
    return HTTP.sendAsync(request, BodyHandlers.ofString()).orTimeout(5, TimeUnit.SECONDS).thenApply(HttpResponse::body);
  }

  String waitOfFiveSeconds(String symbol) throws Exception {
    HttpRequest request = HttpRequest.newBuilder(BASE.resolve(symbol)).build();
    return HTTP.sendAsync(request, BodyHandlers.ofString()).get(5, TimeUnit.SECONDS).body();
  }

  String waitOfFiveSecondsOnAVariable(String symbol) throws Exception {
    CompletableFuture<HttpResponse<String>> answer =
        HTTP.sendAsync(HttpRequest.newBuilder(BASE.resolve(symbol)).build(), BodyHandlers.ofString());
    return answer.get(5, TimeUnit.SECONDS).body();
  }

  private static HttpRequest.Builder limited(HttpRequest.Builder builder) {
    return builder.timeout(Duration.ofSeconds(5));
  }
}
