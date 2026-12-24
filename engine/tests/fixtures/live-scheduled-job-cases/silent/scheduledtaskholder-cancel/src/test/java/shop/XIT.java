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
  @Autowired org.springframework.scheduling.config.ScheduledTaskHolder timers; @BeforeEach void off(){ timers.getScheduledTasks().forEach(t -> t.cancel(false)); }
  @Test void t() { assertThat(relay.send()).isEqualTo(1); }
}

