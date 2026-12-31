package palantir;

import static java.util.stream.Collectors.toList;

import com.example.annotations.Immutable;

import java.util.List;
import java.util.function.Supplier;

/*** A banner that is no Javadoc for google-java-format. */
@Immutable
@SuppressWarnings("unchecked")
public final class Chains<T extends Comparable<? super T>> {
    private static final Logger log = LoggerFactory.getLogger(Chains.class);

    /*** Short. */
    @Deprecated
    private final Supplier<List<String>> names =
            () -> {
                return List.of();
            };

    @Inject
    Chains(
            @Named("first") String first,
            @Named("second") String second,
            @Named("third") String third,
            Clock clock) {
        this.clock = clock;
    }

    void lambdas(List<String> values) {
        values.forEach(
                value -> {
                    print(value);
                });
        values.stream()
                .map(value -> value.trim())
                .filter(value -> !value.isEmpty())
                .sorted()
                .collect(toList());
        values.stream()
                .map(value -> value.trim().toLowerCase(Locale.ROOT))
                .filter(value -> !value.isEmpty())
                .collect(Collectors.toList());
        failureEnrichers.forEach(
                enricher ->
                        enricher.getOutputKeys()
                                .forEach(
                                        enricherKey ->
                                                enrichersByKey
                                                        .computeIfAbsent(
                                                                enricherKey,
                                                                ignored -> new HashSet<>())
                                                        .add(enricher.getClass())));
        FutureUtils.assertNoException(
                applyToVertexAsync(ExecutionJobVertex::cancelWithFuture)
                        .whenComplete(
                                (aVoid, throwable) -> {
                                    finish();
                                }));
        loadFixedSizeLimitForQuery(
                properties,
                "sort_buffer_size_in_bytes",
                v -> commonDescriptor.getConfig().setSortBufferSize(v));
        execute(
                "a name that is long enough to matter",
                anotherArgument,
                () -> {
                    run();
                },
                () -> {
                    stop();
                });
        assertThatThrownBy(
                        () ->
                                client.call(
                                        firstArgument,
                                        secondArgument,
                                        thirdArgument,
                                        fourthArgument,
                                        fifthArgumentHere))
                .isInstanceOf(X.class);
        Function<String, Function<String, String>> curried =
                first ->
                        second ->
                                first.concat(second)
                                        .concat(first)
                                        .concat(second)
                                        .concat(first)
                                        .trim();
        Runnable empty = () -> {};
        method(
                (firstParameterWithName,
                        secondParameterWithName,
                        thirdParameterWithName,
                        fourthParameterName) -> firstParameterWithName);
    }

    T chains(Builder builder) {
        builder.first().second().third();
        var result =
                SomeBuilder.builder()
                        .firstField(someValue)
                        .secondField(anotherValue)
                        .thirdField(yetAnotherValue)
                        .fourthField(last)
                        .build();
        return ImmutableThing.<T>builder()
                .name("a name")
                .value(new Value(1, 2, 3, veryLongArgumentNumberOne, veryLongArgumentNumberTwo))
                .build()
                .get();
    }

    String longCalls() {
        log.info(
                "A log message with one argument that is long enough to need a second line",
                SafeArg.of("value", value),
                e);
        log.warn("short", e);
        Preconditions.checkArgument(
                firstCondition && secondCondition || thirdCondition && fourthCondition,
                "message",
                SafeArg.of("a", a));
        this.fieldWithAVeryLongNameThatTakesALotOfSpace.anotherFieldWithALongName.callWithALongName(
                argumentOne, argumentTwo, three);
        String text =
                firstOperandWithALongName
                        + secondOperandWithALongName
                        + thirdOperandWithALongName * fourthOperandWithALongName;
        boolean both =
                first.isPresent()
                        && second.isPresent()
                        && first.get().equals(second.get())
                        && third.isPresent()
                        && fourth.isPresent();
        var value =
                condition
                        ? someObject.computeTheFirstAlternative(argument)
                        : someObject.computeTheSecondAlternative(argument, other);
        int[] numbers = {1, 2, 3},
                more =
                        new int[] {
                            4, 5, 6,
                        };
        String key = "message.key"; // $NON-NLS-1$
        call(
                "first.key",
                "second.key.that.is.long",
                "third.key.that.is.long.as.well",
                "fourth.key.that.is.long.as.well.too"); //$NON-NLS-1$ //$NON-NLS-2$
        return "a string literal that is far too long for one line of this style, so that it has to"
                   + " be broken into two parts at a space "
                + text;
    }

    @Override
    @Nullable
    public <K, V> Map<K, List<V>> declares(
            @Nonnull final Map<K, V> input, final Function<? super K, ? extends V> by)
            throws IOException, InterruptedException, ExecutionException {
        return null;
    }

    record Point(@JsonProperty("x") int x, @JsonProperty("y") int y) {}

    record Wide(
            @JsonProperty("first") String first,
            @JsonProperty("second") String second,
            @JsonProperty("third") String third)
            implements A, B {
        Wide {
            check(first);
        }
    }

    enum Kind {
        A,
        B {
            @Override
            int value() {
                return 1;
            }
        },
        C(1, 2);

        int value() {
            return 0;
        }
    }
}
