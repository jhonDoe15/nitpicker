package shop.state;

import jakarta.servlet.ServletRequest;
import jakarta.servlet.annotation.WebFilter;
import java.util.ArrayList;
import java.util.List;
import kotlin.coroutines.jvm.internal.ContinuationImpl;
import org.springframework.beans.factory.InitializingBean;
import org.springframework.boot.CommandLineRunner;
import org.springframework.kafka.annotation.KafkaListener;
import org.springframework.stereotype.Component;
import org.springframework.web.bind.annotation.RequestBody;
import org.springframework.web.bind.annotation.RequestHeader;
import org.springframework.web.context.request.RequestContextHolder;

@WebFilter("/*")
class TraceFilter {
  private Object request;

  void doFilter(ServletRequest request) {
    this.request = request;
  }
}

@Component
class Runner implements CommandLineRunner, InitializingBean {
  private Object started;
  private Object initialised;

  @Override
  public void run(String... args) {
    started = RequestContextHolder.getRequestAttributes();
  }

  @Override
  public void afterPropertiesSet() {
    initialised = RequestContextHolder.getRequestAttributes();
  }
}

interface Headers {
  void hit(@RequestHeader String header);
}

@Component
class HeaderCounter implements Headers {
  static String lastHeader;

  @Override
  public void hit(String header) {
    lastHeader = header;
  }
}

@java.lang.annotation.Retention(java.lang.annotation.RetentionPolicy.RUNTIME)
@KafkaListener
@interface Listening {}

@Component
class Consumer {
  private final List<String> consumed = new ArrayList<>();
  private Object saved;

  @Listening
  void consume(String message) {
    consumed.add(message);
  }

  @KafkaListener
  void resume(@RequestBody String body, Resumer cont, kotlin.coroutines.Continuation<Object> completion) {
    Object restored = cont.spilled;
    if (restored != null) {
      saved = restored;
    }
    cont.spilled = body;
  }
}

class Resumer extends ContinuationImpl {
  Object spilled;

  Resumer() {
    super(null);
  }

  @Override
  protected Object invokeSuspend(Object result) {
    return result;
  }
}
