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
  
  @Test void t() { EventRepository r = org.mockito.Mockito.mock(); org.springframework.test.util.ReflectionTestUtils.setField(relay,"events",r); org.mockito.Mockito.when(r.findPending()).thenReturn(java.util.List.of(new Event())); assertThat(relay.send()).isEqualTo(1); }
}

