package org.springframework.web.reactive.function.client;

public interface WebClient {
  WebClient post();

  WebClient uri(String template, Object... values);

  WebClient retrieve();

  Answer toBodilessEntity();

  interface Answer {
    void subscribe();
  }
}
