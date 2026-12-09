package shop.intake;

import com.fasterxml.jackson.annotation.JsonAutoDetect;
import com.fasterxml.jackson.annotation.JsonProperty;
import com.fasterxml.jackson.annotation.JsonSubTypes;
import com.fasterxml.jackson.databind.node.ObjectNode;
import java.util.List;
import java.util.Map;
import java.util.Optional;
import java.util.stream.Stream;
import org.springframework.messaging.handler.annotation.MessageMapping;
import org.springframework.messaging.handler.annotation.Payload;
import org.springframework.messaging.simp.annotation.SubscribeMapping;
import org.springframework.web.bind.annotation.PostMapping;
import org.springframework.web.bind.annotation.RequestBody;
import org.springframework.web.bind.annotation.RestController;

abstract class GenericEdges<T> {
  @PostMapping("/edges/shadow")
  public <T> void shadow(@RequestBody T body) {}

  @PostMapping("/edges/own")
  public <V extends Item> void own(@RequestBody V body) {}
}

@RestController
public class EdgeController extends GenericEdges<Item> {
  @PostMapping("/edges/page")
  public void page(@RequestBody Page<Item> page) {}

  @PostMapping("/edges/lower")
  public void lower(@RequestBody List<? super Wrapper> items) {}

  @PostMapping("/edges/open")
  public void open(@RequestBody Map<String, ? extends Object> values) {}

  @PostMapping("/edges/bags")
  public void bags(@RequestBody Bags bags) {}

  @PostMapping("/edges/leaf")
  public void leaf(@RequestBody Leaf leaf) {}

  @PostMapping("/edges/box")
  public void box(@RequestBody Box<?> box) {}

  @PostMapping("/edges/outer")
  public void outer(@RequestBody Outer<Object>.Inner inner) {}

  @PostMapping("/edges/kinds")
  public void kinds(@RequestBody Kinds kinds) {}

  @MessageMapping("/edges/payload")
  public void payload(@Payload Signal signal, @Deprecated Noise noise) {}

  @SubscribeMapping("/edges/subscribe")
  public void subscribe(Ticket ticket) {}

  @PostMapping("/edges/base")
  public void base(@RequestBody Vehicle vehicle) {}
}

class Item {
  public Object note;
  public Stream<Object> stream;
  public Optional<Object> maybe;
}

class Wrapper {
  public ObjectNode tree;
}

class Page<T> {
  public List<T> items;
  public T[] array;
  public List<T>[] lists;
  public T single;
}

interface Bag extends Iterable<Object> {}

interface Strings extends Iterable<String> {}

class Holder<T> implements Iterable<T> {
  public java.util.Iterator<T> iterator() {
    return null;
  }
}

class Bags {
  public Bag bag;
  public Strings strings;
  public Holder holder;
  public Holder<String> named;
}

class Base<T> {
  public T payload;
}

class Mid<U> extends Base<List<U>> {}

class Leaf extends Mid<Object> {}

class Box<T extends Item> {
  public T item;
}

class Outer<A> {
  class Inner {
    public A value;
    public Object own;
  }
}

@JsonAutoDetect
class Kinds {
  private Object detected;
  @JsonProperty private Object named;
  private Object flagged;
  private Object plain;
  private Map<String, Object> labels;

  public boolean isFlagged() {
    return flagged != null;
  }

  public void labels(Map<String, Object> labels) {
    this.labels = labels;
  }
}

class Signal {
  public Object data;
}

class Noise {
  public Object data;
}

class Ticket {
  public Object data;
}

@JsonSubTypes({})
abstract class Vehicle {
  public String id;
}

class Car extends Vehicle {
  public Object trunk;
}

enum Fuel {
  GAS;
  public Object extra;
}

class Truck extends Car {
  public Fuel fuel;
  public Map<String, Object> cargo;
}
