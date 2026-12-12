package shop.layers.web;

import java.util.List;
import java.util.Map;
import java.util.Optional;
import org.springframework.jdbc.core.JdbcTemplate;
import org.springframework.web.bind.annotation.ModelAttribute;
import org.springframework.web.bind.annotation.RestController;
import shop.layers.data.ItemRepository;
import shop.layers.data.LayerItem;
import shop.layers.data.OrderRepo;

/** Reaches repositories and other controllers in every way the layer rules read. */
@RestController
public class LayerController implements LayerApi {
  private final OrderRepo repo;
  private final JdbcTemplate jdbc;
  private final List<? extends Controllers.Other> others;
  private final Map<String, Optional<Controllers.Nested>> nested;
  private final Class<Controllers.Token> token;
  private final Controllers.Array[] array;

  LayerController(OrderRepo repo, JdbcTemplate jdbc, ItemRepository items) {
    this.repo = repo;
    this.jdbc = jdbc;
    this.others = List.of();
    this.nested = Map.of();
    this.token = Controllers.Token.class;
    this.array = new Controllers.Array[0];
  }

  <T extends Controllers.Bounded> void use(T held) {}

  void make() {
    new Controllers.Built();
  }

  @Override
  public LayerItem show(String id) {
    return null;
  }

  @ModelAttribute
  List<Optional<LayerItem>> items() {
    return List.of();
  }

  @ModelAttribute
  LayerItem[] all() {
    return new LayerItem[0];
  }

  static final class Helper {
    Controllers.Held held;
  }
}
