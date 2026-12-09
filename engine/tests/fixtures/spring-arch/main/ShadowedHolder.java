import org.springframework.stereotype.Component;
import org.springframework.web.context.request.RequestContextHolder;

@Component
public class ShadowedHolder {
  private Flow flow;

  void hold() {
    flow.add(RequestContextHolder.getRequestAttributes());
  }
}
