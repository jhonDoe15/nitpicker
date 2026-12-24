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
  @Nested @org.springframework.transaction.annotation.Transactional class In { @Test void u(){ events.save(new Event()); assertThat(relay.send()).isEqualTo(1);} }
  @Test void t() {  }
}

