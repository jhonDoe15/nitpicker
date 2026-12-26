package nitpicker.designfacts.syntax;

import java.util.Set;
import java.util.stream.Collectors;
import java.util.stream.Stream;

public final class MutableTypes {
  public static final Set<String> CREATED =
      Set.of(
          "ArrayList",
          "LinkedList",
          "HashMap",
          "LinkedHashMap",
          "TreeMap",
          "HashSet",
          "LinkedHashSet",
          "TreeSet",
          "ArrayDeque",
          "PriorityQueue",
          "Stack",
          "Vector",
          "Hashtable",
          "IdentityHashMap",
          "WeakHashMap",
          "EnumMap",
          "ConcurrentHashMap",
          "ConcurrentLinkedQueue",
          "ConcurrentLinkedDeque",
          "CopyOnWriteArrayList",
          "CopyOnWriteArraySet",
          "ConcurrentSkipListMap",
          "ConcurrentSkipListSet",
          "LinkedBlockingQueue",
          "ArrayBlockingQueue",
          "LinkedBlockingDeque",
          "StringBuilder",
          "StringBuffer",
          "BitSet",
          "Properties");
  private static final Set<String> DECLARED =
      Set.of(
          "List",
          "Map",
          "Set",
          "Collection",
          "Deque",
          "Queue",
          "SortedMap",
          "SortedSet",
          "NavigableMap",
          "NavigableSet",
          "BlockingQueue",
          "BlockingDeque",
          "ConcurrentMap");
  public static final Set<String> RECEIVERS =
      Stream.concat(CREATED.stream(), DECLARED.stream()).collect(Collectors.toUnmodifiableSet());

  private MutableTypes() {}
}
