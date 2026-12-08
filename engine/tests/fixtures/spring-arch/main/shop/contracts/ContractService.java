package shop.contracts;

import jakarta.servlet.http.HttpServletRequest;
import jakarta.servlet.http.HttpServletResponse;
import java.sql.Connection;
import org.springframework.http.HttpEntity;
import org.springframework.http.ResponseEntity;
import org.springframework.stereotype.Service;
import shop.layers.data.ItemRepository;

@Service
public class ContractService {
  public ResponseEntity<Connection> view() {
    return null;
  }

  public HttpServletRequest request() {
    return null;
  }

  public HttpServletResponse response() {
    return null;
  }

  public HttpEntity<String> entity() {
    return null;
  }

  public ItemRepository items() {
    return null;
  }

  public static class Helper {
    public Connection connection() {
      return null;
    }
  }
}
