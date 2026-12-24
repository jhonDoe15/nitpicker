package shop;
import static org.assertj.core.api.Assertions.assertThat;
import org.junit.jupiter.api.*;
import org.springframework.beans.factory.annotation.Autowired;
import org.springframework.boot.test.context.SpringBootTest;
import org.springframework.context.annotation.*;
import org.springframework.test.context.*;
@SpringBootTest
class XIT  {
  @Autowired Relay relay; @Autowired EventRepository events;
  void settle(){ org.awaitility.Awaitility.await().until(() -> true); }
  @Test void t() { relay.sendAlone(); settle(); assertThat(events.findById(1).getStatus()).isEqualTo("SENT"); }
}

