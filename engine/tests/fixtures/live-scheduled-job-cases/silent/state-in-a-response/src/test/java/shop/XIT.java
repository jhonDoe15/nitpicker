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
  @Autowired org.springframework.boot.test.web.client.TestRestTemplate rest;
  @Test void t() { Event made = rest.postForObject("/events", null, Event.class); assertThat(made.getStatus()).isEqualTo("PENDING"); relay.send(); assertThat(events.findById(1).getStatus()).isEqualTo("SENT"); }
}

