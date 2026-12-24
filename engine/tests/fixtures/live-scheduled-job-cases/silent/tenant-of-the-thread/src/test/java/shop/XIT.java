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
  @BeforeEach void t0(){ TenantContext.setTenant("acme"); }
  @Test void t() { assertThat(relay.send()).isEqualTo(1); }
}

