package org.example.web;

import org.springframework.web.bind.annotation.ExceptionHandler;

public class BaseAdvice {
  @ExceptionHandler(Exception.class)
  public String handle(Exception error) {
    return error instanceof IllegalStateException ? "state" : "other";
  }
}
