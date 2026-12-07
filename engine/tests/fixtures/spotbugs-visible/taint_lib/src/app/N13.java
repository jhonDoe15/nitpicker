package app;
import java.util.List;
import java.util.Map;
import org.springframework.jdbc.core.namedparam.NamedParameterJdbcTemplate;
public class N13 {
  private String build(String status) { return "select email from account where status = '" + status + "'"; }
  public List<String> viaSubclass(MyTemplate t, String status) { return t.queryForList(build(status), Map.of(), String.class); }
  public List<String> direct(NamedParameterJdbcTemplate t, String status) { return t.queryForList(build(status), Map.of(), String.class); }
}
