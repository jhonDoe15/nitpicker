package f;

import java.util.ArrayList;
import java.util.List;
import java.util.Map;
import lombok.*;
import lombok.experimental.*;

@Builder(toBuilder = true)
@AllArgsConstructor
@NoArgsConstructor
class Order {
    @Builder.Default private List items = new ArrayList(List.of("a"));
    @Builder.Default private String name = (String) "x";
    @Singular private List<List> rows;
    @With private List tail;
    @Deprecated @Getter @Setter private String old;
    @Getter(AccessLevel.PROTECTED) private List<String> names;
}

@SuperBuilder
class Base { List base; }

@SuperBuilder
class Derived extends Base { List<String> more; }

@UtilityClass
class Tools {
    List made() { return new ArrayList(); }
    int size(List<String> of) { return of.size(); }
}

@FieldDefaults(makeFinal = true, level = AccessLevel.PRIVATE)
@RequiredArgsConstructor(staticName = "of")
class Point { List xs; String label; }

@Accessors(fluent = true, chain = true)
@Getter @Setter
class Fluent { List<String> parts; List raws; }

@FieldNameConstants
class Named { String a; List b; }

@Value(staticConstructor = "make")
class Held<T> { T item; List others; }

@EqualsAndHashCode @ToString(of = "a")
class Printed { List a; }

@StandardException
class Failure extends RuntimeException {}
