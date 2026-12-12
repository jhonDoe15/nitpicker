package shop.contracts;

import java.sql.ResultSet;
import org.springframework.jdbc.core.RowMapper;
import org.springframework.jdbc.core.RowSource;

public class Mapper extends RowSource implements RowMapper<String> {
  @Override
  public String mapRow(ResultSet rows, int number) {
    return "";
  }

  public String mapRow(ResultSet rows) {
    return "";
  }

  @Override
  public ResultSet rows() {
    return null;
  }
}
