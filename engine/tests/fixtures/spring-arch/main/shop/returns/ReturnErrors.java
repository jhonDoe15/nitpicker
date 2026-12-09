package shop.returns;

import org.springframework.web.bind.annotation.ExceptionHandler;
import org.springframework.web.bind.annotation.RestControllerAdvice;

@RestControllerAdvice
public class ReturnErrors {
  @ExceptionHandler(ReturnProblem.class)
  String problem(ReturnProblem error) {
    return "conflict";
  }

  @ExceptionHandler
  String fallback(Exception error) {
    if (error instanceof ReturnClosed) {
      return "closed";
    }
    return "error";
  }
}
