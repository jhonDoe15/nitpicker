package p;

import java.io.IOException;
import java.net.URI;
import java.net.http.HttpClient;
import java.net.http.HttpRequest;
import java.net.http.HttpResponse.BodyHandlers;
import java.time.Duration;

class EveryRequestLimited {
  private final HttpClient http = HttpClient.newHttpClient();

  String load(URI uri) throws IOException, InterruptedException {
    HttpRequest request = HttpRequest.newBuilder(uri).timeout(Duration.ofSeconds(5)).build();
    return http.send(request, BodyHandlers.ofString()).body();
  }

  int check(URI uri) throws IOException, InterruptedException {
    HttpRequest.Builder request = HttpRequest.newBuilder(uri);
    request.timeout(Duration.ofSeconds(1));
    return http.send(request.build(), BodyHandlers.discarding()).statusCode();
  }
}

class BuilderWithEveryRequestLimited {
  private final HttpClient http = HttpClient.newBuilder().followRedirects(HttpClient.Redirect.NORMAL).build();

  String load(URI uri) throws IOException, InterruptedException {
    return http.send(HttpRequest.newBuilder(uri).timeout(Duration.ofSeconds(5)).build(), BodyHandlers.ofString()).body();
  }
}

class OneRequestWithoutLimit {
  private final HttpClient http = HttpClient.newHttpClient();

  String load(URI uri) throws IOException, InterruptedException {
    return http.send(HttpRequest.newBuilder(uri).timeout(Duration.ofSeconds(5)).build(), BodyHandlers.ofString()).body();
  }

  int check(URI uri) throws IOException, InterruptedException {
    return http.send(HttpRequest.newBuilder(uri).build(), BodyHandlers.discarding()).statusCode();
  }
}

class RequestsOfOthers {
  private final HttpClient http = HttpClient.newHttpClient();

  int send(HttpRequest request) throws IOException, InterruptedException {
    return http.send(request, BodyHandlers.discarding()).statusCode();
  }
}

class ClientForOthers {
  private final HttpClient http = HttpClient.newHttpClient();

  HttpClient client() {
    return http;
  }

  int ping(URI uri) throws IOException, InterruptedException {
    HttpRequest request = HttpRequest.newBuilder(uri).timeout(Duration.ofSeconds(1)).build();
    return http.send(request, BodyHandlers.discarding()).statusCode();
  }
}
