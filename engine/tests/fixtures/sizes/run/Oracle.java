import cases.Grows;
import cases.LookAlikes;
import cases.Orders;
import cases.Stays;
import cases.Traps;
import cases.fields.Built;
import cases.mybatis.ItemExample;
import cases.mybatis.Items;
import cases.mybatis.Mapped;
import com.github.pagehelper.PageHelper;
import jakarta.persistence.EntityManager;
import jakarta.persistence.Query;
import java.lang.reflect.Array;
import java.lang.reflect.InvocationHandler;
import java.lang.reflect.InvocationTargetException;
import java.lang.reflect.Method;
import java.lang.reflect.Modifier;
import java.lang.reflect.Proxy;
import java.nio.file.Files;
import java.nio.file.Path;
import java.util.ArrayList;
import java.util.Collection;
import java.util.List;
import java.util.Map;
import java.util.stream.Collectors;
import java.util.stream.IntStream;
import org.springframework.data.domain.Pageable;
import org.apache.ibatis.session.RowBounds;
import org.springframework.jdbc.core.JdbcOperations;
import org.springframework.jdbc.core.namedparam.NamedParameterJdbcOperations;

public final class Oracle {
    private static final int LITTLE = 20;
    private static final int MUCH = 200;

    public static void main(String[] args) throws Exception {
        for (Class<?> kind : List.of(
                Grows.class, Stays.class, LookAlikes.class, Traps.class, Mapped.class, Built.class)) {
            for (Method method : kind.getDeclaredMethods()) {
                if (Modifier.isPublic(method.getModifiers()) && method.getReturnType() != void.class) {
                    System.out.println(kind.getSimpleName() + "." + method.getName() + " "
                            + size(kind, method, LITTLE) + " " + size(kind, method, MUCH));
                }
            }
        }
    }

    private static int size(Class<?> kind, Method method, int rows) throws Exception {
        Object made = make(kind, rows);
        Object[] given = IntStream.range(0, method.getParameterCount())
                .mapToObj(at -> argument(method.getParameterTypes()[at], method.getName(), rows))
                .toArray();
        try {
            Object result = method.invoke(made, given);
            if (result instanceof Collection<?> all) {
                return all.size();
            }
            return result instanceof Map<?, ?> map ? map.size() : Array.getLength(result);
        } catch (InvocationTargetException failed) {
            throw new IllegalStateException(method.toString(), failed);
        }
    }

    private static List<String> rows(int count) {
        return IntStream.range(0, count)
                .mapToObj(at -> "row" + at)
                .collect(Collectors.toCollection(ArrayList::new));
    }

    private static Object argument(Class<?> type, String method, int rows) {
        if (type == boolean.class) {
            return true;
        }
        if (type == Grows.Lines.class) {
            return new Grows.Lines(rows(rows));
        }
        if (type == Pageable.class) {
            return (Pageable) () -> 7;
        }
        if (type == ItemExample.class) {
            ItemExample example = new ItemExample();
            example.createCriteria().andIdIn(List.of(1, 2));
            return example;
        }
        if (method.equals("byIds")) {
            return IntStream.range(0, rows).boxed().toList();
        }
        return method.equals("reassigned") ? List.of() : rows(rows);
    }

    private static Object make(Class<?> kind, int rows) throws Exception {
        Path file = Files.createTempFile("rows", ".txt");
        file.toFile().deleteOnExit();
        Files.write(file, rows(rows));
        if (kind == Grows.class) {
            return new Grows(orders(rows), entities(rows), file, sql(JdbcOperations.class, rows),
                    sql(NamedParameterJdbcOperations.class, rows));
        }
        if (kind == Stays.class) {
            return new Stays(orders(rows), entities(rows), sql(JdbcOperations.class, rows));
        }
        if (kind == Built.class) {
            return new Built();
        }
        if (kind == Mapped.class) {
            return new Mapped(items(rows));
        }
        return kind == Traps.class ? new Traps(orders(rows), entities(rows)) : new LookAlikes(orders(rows));
    }

    private static Items items(int rows) {
        return fake(Items.class, (proxy, method, args) -> {
            int found = switch (method.getName()) {
                case "three", "sorted", "limitedByFragment" -> Math.min(3, rows);
                case "byIds" -> ((List<?>) args[0]).size();
                case "bounded" -> Math.min(((RowBounds) args[0]).limit(), rows);
                case "byId", "ranked" -> Math.min(3, rows);
                case "maybeId" -> args[0] == null ? rows : Math.min(1, rows);
                case "wrapped" -> ((Items.Wanted) args[0]).ids().size();
                case "pageBounds" -> Math.min(((RowBounds) args[0]).limit(), rows);
                case "byExample" -> ((ItemExample) args[0]).found(rows);
                default -> rows;
            };
            return rows(PageHelper.take(found));
        });
    }

    private static <T> T sql(Class<T> type, int rows) {
        return fake(type, (proxy, method, args) -> rows(((String) args[0]).endsWith("limit 3") ? 3 : rows));
    }

    private static <T> T fake(Class<T> type, InvocationHandler handler) {
        return type.cast(Proxy.newProxyInstance(type.getClassLoader(), new Class<?>[] {type}, handler));
    }

    private static Orders orders(int rows) {
        return fake(Orders.class, (proxy, method, args) -> {
            if (method.isDefault()) {
                return InvocationHandler.invokeDefault(proxy, method, args);
            }
            if (method.getName().equals("saveAll")) {
                return args[0];
            }
            if (method.getName().equals("findByIdIn")) {
                return rows(((List<?>) args[0]).size());
            }
            if (method.getName().equals("findAllById")) {
                return rows(((List<?>) args[0]).size());
            }
            if (method.getName().startsWith("findTop3")) {
                return rows(Math.min(3, rows));
            }
            boolean paged = args != null && args.length == 2;
            return rows(paged ? Math.min(((Pageable) args[1]).size(), rows) : rows);
        });
    }

    private static EntityManager entities(int rows) {
        return fake(EntityManager.class, (manager, create, text) -> {
            int[] most = {rows};
            return fake(Query.class, (query, method, args) -> {
                if (method.getName().equals("setMaxResults")) {
                    most[0] = Math.min((Integer) args[0], rows);
                    return query;
                }
                return rows(most[0]);
            });
        });
    }
}
