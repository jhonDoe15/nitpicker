import java.util.List;
import java.util.Map;
import org.springframework.web.bind.annotation.GetMapping;
import org.springframework.web.bind.annotation.PostMapping;
import org.springframework.web.bind.annotation.RequestBody;

class Page {
  @GetMapping("/")
  String page(Map<String, Object> model) {
    model.put("time", 1);
    return "page";
  }

  @PostMapping("/")
  String save(@RequestBody Map<String, Object> body) {
    body.put("time", 1);
    return "page";
  }

  @GetMapping("/rows")
  String rows(List<String> rows) {
    rows.add("a");
    return "page";
  }

  void fill(Map<String, Object> model) {
    model.put("time", 1);
  }
}
