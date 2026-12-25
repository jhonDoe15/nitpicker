package p;

import java.net.URI;
import java.net.http.HttpClient;
import java.net.http.HttpRequest;
import java.net.http.HttpResponse;
import java.net.http.HttpResponse.BodyHandlers;
import java.time.Duration;
import java.util.List;
import java.util.concurrent.CompletableFuture;

class ResultsKeptAfterAnOpenWait {
  private final HttpClient http = HttpClient.newBuilder().connectTimeout(Duration.ofSeconds(1)).build();

  HttpResponse<String> joinedAndReturned(URI uri) {
    HttpRequest request = HttpRequest.newBuilder(uri).build();
    HttpResponse<String> answer = http.sendAsync(request, BodyHandlers.ofString()).join();
    return answer;
  }

  int bodyKeptAndParsed(URI uri) throws Exception {
    String body = http.sendAsync(HttpRequest.newBuilder(uri).build(), BodyHandlers.ofString()).get().body();
    return Integer.parseInt(body);
  }

  String laterStepJoined(URI uri) {
    HttpRequest request = HttpRequest.newBuilder(uri).build();
    CompletableFuture<String> body = http.sendAsync(request, BodyHandlers.ofString()).thenApply(HttpResponse::body);
    String text = body.join();
    return text;
  }

  String joinedByAnotherMethod(URI uri) {
    HttpRequest request = HttpRequest.newBuilder(uri).build();
    return send(request).join().body();
  }

  private CompletableFuture<HttpResponse<String>> send(HttpRequest request) {
    return http.sendAsync(request, BodyHandlers.ofString());
  }
}

class ClientWithAnOpenWait {
  private final HttpClient http = HttpClient.newHttpClient();

  int load(HttpRequest request) throws Exception {
    String body = http.sendAsync(request, BodyHandlers.ofString()).get().body();
    return Integer.parseInt(body);
  }
}

class AnswersJoinedInAStream {
  private final HttpClient http = HttpClient.newBuilder().connectTimeout(Duration.ofSeconds(1)).build();

  List<HttpResponse<String>> lambdaWithBraces(List<URI> uris) {
    return uris.stream().map(uri -> {
      return http.sendAsync(HttpRequest.newBuilder(uri).build(), BodyHandlers.ofString());
    }).map(CompletableFuture::join).toList();
  }

  List<HttpResponse<String>> lambdaWithoutBraces(List<URI> uris) {
    return uris.stream().map(uri -> http.sendAsync(HttpRequest.newBuilder(uri).build(), BodyHandlers.ofString()))
        .map(CompletableFuture::join).toList();
  }
}
