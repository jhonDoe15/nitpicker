package org.springframework.web.client;

import org.springframework.http.HttpEntity;
import org.springframework.http.ResponseEntity;

public class RestTemplate {
  public <T> ResponseEntity<T> getForEntity(String url, Class<T> type) {
    return null;
  }

  public <T> T getForObject(String url, Class<T> type) {
    return null;
  }

  public <T> ResponseEntity<T> exchange(String url, HttpEntity<?> request, Class<T> type) {
    return null;
  }
}
