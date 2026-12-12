package org.springframework.web.server;

public class ResponseStatusException extends RuntimeException {
  public ResponseStatusException(org.springframework.http.HttpStatus status, String reason, Throwable cause) {
    super(reason, cause);
  }
}
