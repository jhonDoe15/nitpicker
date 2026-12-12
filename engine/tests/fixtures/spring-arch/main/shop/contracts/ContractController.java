package shop.contracts;

import jakarta.persistence.EntityManager;
import jakarta.servlet.http.HttpServletResponse;
import java.sql.ResultSet;
import org.springframework.http.ResponseEntity;
import org.springframework.web.bind.annotation.RestController;
import shop.layers.data.ItemRepository;

@RestController
public class ContractController {
  public ResultSet export() {
    return null;
  }

  public EntityManager manager() {
    return null;
  }

  public ItemRepository items() {
    return null;
  }

  public HttpServletResponse write() {
    return null;
  }

  public ResponseEntity<String> view() {
    return null;
  }
}
