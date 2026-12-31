package sample.shapes;

import java.util.List;
import java.util.stream.Collectors;

class Expressions {
    int sums = 1 + 2 * 3 - (4 / 5) % 6 << 2 >>> 1 & 0xFF | 3 ^ ~7;
    boolean all =
            firstCondition && secondCondition
                    || thirdConditionWithAVeryLongName && fourthConditionWithAVeryLongName
                    || !fifth;
    Object chosen =
            conditionThatIsRatherLong
                    ? computeTheFirstAlternativeOfThem(argument)
                    : computeTheSecondAlternativeOfThem(argument);
    int[][] grid = new int[3][],
            table =
                    {
                        {1, 2}, {3, 4},
                    },
            more = new int[] {1, 2, 3};
    String text = "a" + b + 'c' + 1.5f + 0x1p3 + 1_000L + null + true;
    Runnable run = () -> {}, other = () -> run.run();
    Supplier<List<String>> maker = ArrayList<String>::new;
    Function<Integer, int[]> array = int[]::new;

    void calls() {
        list.stream()
                .filter(value -> value.isPresentAndReadyToBeUsed())
                .map(Value::get)
                .flatMap((a) -> a.stream())
                .collect(Collectors.toList());
        ImmutableMap.<String, Integer>builder()
                .put("one", 1)
                .put("two", 2)
                .put("three", 3)
                .put("four", 4)
                .build()
                .forEach(
                        (k, v) -> {
                            System.out.println(k);
                        });
        someObject
                .someField
                .anotherField
                .method(first, second)
                .another(third, fourth, fifth)
                .yetAnotherOneThatIsLong(sixth);
        com.example.deeply.nested.packages.SomeClassName.staticMethodName(
                        argumentNumberOne, argumentNumberTwo)
                .then();
        this.value = other.value = compute();
        value += 1;
        value >>>= 2;
        i++;
        --j;
        x = - -y;
        z = + +y;
        z = -(-1);
        methodWithManyArguments(
                argumentNumberOne,
                argumentNumberTwo,
                argumentNumberThree,
                argumentNumberFour,
                five);
        Object made =
                outer.new Inner<>(1) {
                    int field;
                };
        Object cast = (List<String> & Serializable) (Object) made;
        boolean is =
                made instanceof String s && s.length() > 1 || made instanceof Point(int x, var y);
        int result =
                switch (kind) {
                    case A, B -> 1;
                    case C -> {
                        yield 2;
                    }
                    case Point(int x, int y) when x > y -> x;
                    case null, default -> throw new IllegalStateException();
                };
        BiFunction<Integer, Integer, Integer> add =
                (Integer firstValueToAdd, Integer secondValueToAdd) ->
                        firstValueToAdd + secondValueToAdd;
        logger.atInfo().withCause(problem).log(
                "Something happened that is worth a line: %s and also %s", first, second);
        assertThat(actualValueOfTheComputation)
                .isEqualTo(expectedValueOfTheComputation)
                .isNotNull()
                .isSameAs(x);
        return;
    }
}
