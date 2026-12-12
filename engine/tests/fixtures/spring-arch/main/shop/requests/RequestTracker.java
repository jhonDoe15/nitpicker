package shop.requests;

import org.springframework.web.context.request.RequestAttributes;
import org.springframework.web.context.request.RequestContextHolder;

public class RequestTracker {
  static RequestAttributes last;

  RequestTracker() {
    last = RequestContextHolder.getRequestAttributes();
  }
}
