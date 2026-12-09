package shop.state;

import java.util.ArrayList;
import java.util.List;
import org.springframework.stereotype.Component;

@Component
class Writers implements Writer {
  private final List<String> written = new ArrayList<>();

  @Override
  public void write(String text) {
    written.add(text);
  }
}

class QuietWriter implements Writer {
  private String last;

  @Override
  public void write(String text) {
    last = text;
  }
}
