package shop.contracts;

import jakarta.persistence.EntityManager;
import jakarta.servlet.ServletResponse;
import jakarta.ws.rs.Path;
import java.sql.ResultSet;

@Path("/things")
public class Resource {
  public EntityManager manager() {
    return null;
  }

  public ResultSet rows() {
    return null;
  }

  public ServletResponse write() {
    return null;
  }
}
