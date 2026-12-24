package shop;
import static org.assertj.core.api.Assertions.assertThat;
import org.junit.jupiter.api.*;
import org.springframework.beans.factory.annotation.Autowired;
import org.springframework.boot.test.context.SpringBootTest;
import org.springframework.context.annotation.*;
import org.springframework.test.context.*;
@SpringBootTest @org.springframework.test.context.bean.override.mockito.MockitoBean(types=EventRepository.class)
class XIT  {
  @Autowired Relay relay; @Autowired EventRepository events;
  
  @Test void t() { assertThat(relay.send()).isEqualTo(1); }
}

