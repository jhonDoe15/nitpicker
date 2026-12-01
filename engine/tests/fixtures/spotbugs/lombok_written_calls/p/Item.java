package p;

import lombok.Builder;
import lombok.Data;

@Data
@Builder
public class Item {
    private String name;
    private int count;

    public void touch() {
        getName();
        toString();
        hashCode();
        setCount(3);
        Item.builder().name("x");
    }

    public static void use(Item item) {
        item.getName();
        item.toString();
        Item.builder().count(1);
        ItemBuilder builder = Item.builder();
        builder.name("n");
        builder.build();
    }
}
