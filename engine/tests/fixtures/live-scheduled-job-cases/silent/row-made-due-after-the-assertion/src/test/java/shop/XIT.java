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
  @Autowired org.springframework.jdbc.core.JdbcTemplate jdbc;
  @Test void t() { assertThat(events.findById(1).getStatus()).isEqualTo("PENDING"); jdbc.update("update event set created_at = now() - interval '2 hours'"); relay.send(); assertThat(events.findById(1).getStatus()).isEqualTo("EXPIRED"); }
}

