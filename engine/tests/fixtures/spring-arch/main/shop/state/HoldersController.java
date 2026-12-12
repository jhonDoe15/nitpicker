package shop.state;

import java.util.ArrayList;
import java.util.Arrays;
import java.util.Collections;
import java.util.HashMap;
import java.util.List;
import java.util.Map;
import java.util.Objects;
import java.util.concurrent.atomic.AtomicReference;
import org.springframework.beans.factory.annotation.Autowired;
import org.springframework.security.core.context.SecurityContextHolder;
import org.springframework.web.bind.annotation.ExceptionHandler;
import org.springframework.web.bind.annotation.GetMapping;
import org.springframework.web.bind.annotation.InitBinder;
import org.springframework.web.bind.annotation.PostMapping;
import org.springframework.web.bind.annotation.RequestBody;
import org.springframework.web.bind.annotation.RequestParam;
import org.springframework.web.bind.annotation.RestController;
import org.springframework.web.context.request.WebRequest;

@RestController
public class HoldersController {
  static String[] lastNames = new String[4];
  static Object[][] grid = new Object[2][2];
  private final List<String> listed = new ArrayList<>();
  private final List<String> guarded = new ArrayList<>();
  private final AtomicReference<String> latest = new AtomicReference<>();
  private final Map<String, List<String>> buckets = new HashMap<>();
  private final Map<String, String> entries = new HashMap<>();
  private final StringBuilder text = new StringBuilder();
  private final String[] filled = new String[3];
  private Object principal;
  private String web;
  private String binder;
  private String failure;
  @Autowired private List<String> injected;
  private final Writer writer;
  private final Ledger ledger;
  private final ImportedHolder holder;
  private final Basket basket;
  private final Inner inner = new Inner();

  HoldersController(Writer writer, Ledger ledger, ImportedHolder holder, Basket basket) {
    this.writer = writer;
    this.ledger = ledger;
    this.holder = holder;
    this.basket = basket;
  }

  @PostMapping("/copy")
  public void copy(@RequestBody String[] names) {
    System.arraycopy(names, 0, lastNames, 0, names.length);
    Collections.addAll(listed, names);
    Arrays.fill(filled, names[0]);
  }

  @PostMapping("/grid")
  public void grid(@RequestBody String cell) {
    grid[0][1] = cell;
  }

  @GetMapping("/guard")
  public void guard(@RequestParam String name) {
    Objects.requireNonNull(guarded).add(name);
  }

  @GetMapping("/latest")
  public void latest(@RequestParam String name) {
    latest.set(name);
  }

  @GetMapping("/bucket")
  public void bucket(@RequestParam String name) {
    buckets.get("all").add(name);
  }

  @GetMapping("/entry")
  public void entry(@RequestParam String name) {
    for (Map.Entry<String, String> found : entries.entrySet()) {
      found.setValue(name);
    }
  }

  @GetMapping("/text")
  public void text(@RequestParam String name) {
    text.append(name);
  }

  @GetMapping("/principal")
  public void principal() {
    principal = SecurityContextHolder.getContext().getAuthentication();
  }

  @GetMapping("/web")
  public void web(WebRequest request) {
    web = request.getParameter("q");
  }

  @InitBinder
  public void binder(String name) {
    binder = name;
  }

  @ExceptionHandler
  public void failed(RuntimeException problem) {
    failure = problem.getMessage();
  }

  @GetMapping("/injected")
  public void injected(@RequestParam String name) {
    injected.add(name);
  }

  @GetMapping("/write")
  public void write(@RequestParam String name) {
    writer.write(name);
  }

  @GetMapping("/ledger")
  public void ledger(@RequestParam String name) {
    ledger.record(name);
  }

  @GetMapping("/holder")
  public void holder(@RequestParam String name) {
    holder.keep(name);
  }

  @GetMapping("/basket")
  public void basket(@RequestParam String name) {
    basket.add(name);
  }

  @GetMapping("/registry")
  public void registry(@RequestParam String name) {
    Registry.INSTANCE.put(name);
    Mode.ON.seen.add(name);
  }

  @GetMapping("/inner")
  public void inner(@RequestParam String name) {
    inner.keep(name);
  }

  @GetMapping("/filtered")
  public void filtered(@RequestParam String name) {
    listed.stream().filter(found -> found.equals(name)).forEach(guarded::add);
  }

  class Inner {
    void keep(String name) {
      listed.add(name);
    }
  }
}
