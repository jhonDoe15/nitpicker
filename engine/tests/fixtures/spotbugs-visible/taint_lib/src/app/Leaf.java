package app;
import java.util.List;
import java.util.Map;
public class Leaf extends lib.LibMid {
  public List<String> call(String status) { return queryForList("select email from account where status = '" + status + "'", Map.of(), String.class); }
}
