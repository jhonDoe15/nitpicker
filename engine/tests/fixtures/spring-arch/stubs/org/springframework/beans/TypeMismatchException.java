package org.springframework.beans;

public class TypeMismatchException extends RuntimeException {
  public TypeMismatchException(Object value, Class<?> type) {
    super(String.valueOf(value));
  }
}
