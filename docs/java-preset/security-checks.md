# Security checks (find-sec-bugs)

Part of the [Java preset guide](../java-preset.md).

SpotBugs runs with the [find-sec-bugs](https://find-sec-bugs.github.io/) plugin, pinned exactly in
the init script's map (`findSecBugs`) and downloaded at run time like the other tools; it is
LGPL-3.0, run unmodified (see [CONTRIBUTING.md](../../CONTRIBUTING.md#licenses)). It is on for every
Java project, at the same confidence as SpotBugs itself (`-medium`, plus the priority-3 rows of the
patterns `languages/java/gradle/security/low-priority.xml` names, such as `CRLF_INJECTION_LOGS`,
`TDES_USAGE`, `LDAP_ANONYMOUS` and `IMPROPER_UNICODE`), and costs about two seconds of CPU
on a small project plus a taint analysis that grows with the code. Its findings print as
`spotbugs/<PATTERN>` (for example `spotbugs/SQL_INJECTION_SPRING_JDBC`), which is also the `rule` of a
config exception.

On a module nitpicker's engine covers, the patterns rebuilt on the engine are reported and no SpotBugs JVM starts
(#4499). The detectors not rebuilt yet (`languages/java/builds/spotbugs/detectors/spotbugs-left.json`, among them
template injection and entity leaks) then report nothing, and the run says how many did not run; set
`NITPICKER_SPOTBUGS_JVM=1` to run SpotBugs for them as before.

Every message is rewritten to the allowed form, for example: "Pass values as bind parameters (...)
and never build query text from input."; the gate appends the shared exception sentence for
`spotbugs/SQL_INJECTION_JPA`, as it does for every rule. The texts live in
`languages/java/adapters/security/advice-groups.mts`; a test requires one for every pattern of the
pinned plugin version, so a plugin bump that adds a pattern fails until the pattern is either
given advice or excluded with a reason. Identity is the sink plus the enclosing class and method
name, without the parameter types, so two findings of one pattern in different methods are told
apart, and neither a move within a file nor a changed parameter type re-reports them.

What the detectors catch, grouped: SQL, JPQL, LDAP, XPath, command, expression (SpEL, EL, OGNL,
scripts) and template injection; path traversal and file disclosure; XXE; deserialization
(`ObjectInputStream`, `XMLDecoder`, Jackson default typing); SSRF through `URL`; open redirects;
XSS in servlets; HTTP response splitting and log forging; weak digests, DES, ECB, static IVs, hard
coded keys and passwords, predictable random numbers, trust-all `TrustManager`s; and the Spring
detectors: permissive CORS,
entities returned from or bound in controllers, Spring file disclosure and unvalidated redirects.

**What is left out, and why.** Two groups, both in `languages/java/gradle/security/exclude.xml`.
The plugin's informational markers, which say where input enters the code and are not defects
(nothing to fix, so no allowed form and no meaningful exception): the `*_ENDPOINT` patterns
(Spring, JAX-RS, JAX-WS, Struts, Tapestry, Wicket), the `SERVLET_*` source markers and
`COOKIE_USAGE`; they are also low confidence and would not reach the `-medium` report anyway. And
two patterns that nitpicker's own PMD rules already report, so a violation would print twice:
`SPRING_CSRF_UNRESTRICTED_REQUEST_MAPPING` (same shape as `pmd/SpringComposedMapping`) and
`SPRING_CSRF_PROTECTION_DISABLED` (it catches only `csrf().disable()` and flags stateless APIs;
`pmd/SpringCsrfDisabled` catches every form and allows a stateless chain). Everything else the plugin has stays on, including detectors for
frameworks a project may not use (Struts, Android, JSP): they find nothing without those APIs and
cost nothing. Rules that can flag correct code stay on and carry the exception route; the
common case is `WEAK_MESSAGE_DIGEST_MD5` or `_SHA1` for an ETag or a legacy interface.

**Where the engine reports less than find-sec-bugs.** The maintainers decided in #3900 to drop
false positives even where that departs from the plugin (see the engine README, "Known differences
from SpotBugs"): `PREDICTABLE_RANDOM` is reported only where the generated numbers may become a
secret (a token, password, key, salt, nonce, session, code, id and similar names), never for
`new Random(seed)` with a literal or constant seed, so jitter, sampling, benchmarks and test data
pass; `PATH_TRAVERSAL_IN` and `URLCONNECTION_SSRF_FD` are reported only for a value traced to
request input, not for a directory or endpoint that comes from a parameter, a field or configuration;
`REDOS` is dropped only for an anchored pattern (`String.matches` or a leading `^`) that both regex
engines read alike, that matches every input in one way only (a deterministic position automaton,
no double empty match) and that `BacktrackingRegex`'s check finds linear, and a `text.matches(p)` after a check that caps `text`'s length at 256 or less is
reported at priority 3 instead of 2 when that automaton check proves the pattern linear.

More shapes that no one can act on are left out, each a known difference from the plugin:

- `CRLF_INJECTION_LOGS`: a statement whose logged values are all numbers, booleans, `UUID`s, `java.time`
  values, enums, HTTP status codes or literals is dropped, since none can hold a line break. One whose only other
  values are caught exceptions or their messages is a note. It stays as find-sec-bugs rated it when the caught type
  parses or validates input, or is a broad type around a parsing call. A value whose type the file does not show
  (an inherited field, a lambda parameter, a ternary) is kept.
- `IMPROPER_UNICODE`: dropped when every case folding of the statement compares with a format or protocol literal
  (`csv`, `json`, a MIME type, a file extension, `http` and the like) or an enum name, and neither the method nor
  its class names anything an allow or deny decision is made on (a role, user, password, key, token, path, host and
  the like).
- `INFORMATION_EXPOSURE_THROUGH_AN_ERROR_MESSAGE`: a stack trace printed to `System.out`, `System.err` or, through a
  writer made in the same method, into a `StringWriter` or `ByteArrayOutputStream` is dropped, because it reaches no
  client by itself. One written to memory stays when the method uses a servlet response. A text that another method
  sends to a client later is missed.
- `POTENTIAL_XML_INJECTION`: dropped when the appended value was escaped in the same method: by a method named for it
  (`escape(x)`, `htmlEncode(x)`, not `unescape(x)`) or by `x.replace("<", "&lt;")`, directly or through a local.
- `PERMISSIVE_CORS`: dropped when the origin sent back was looked up first, in an `if` around the call such as
  `if (ALLOWED.contains(origin))`. A test of a part of the origin (`origin.contains("example.org")`) keeps it.
- `AA_ASSERTION_OF_ARGUMENTS`: `assert track(this)` is dropped, since `this` is no argument of the method.
- `ASE_ASSERTION_WITH_SIDE_EFFECT`: `assert on = true`, as the whole condition, the usual way to ask whether assertions
  run, is dropped, and `ASE_ASSERTION_WITH_SIDE_EFFECT_METHOD` needs the verb as a word of its own (`add`, `addAll`, not
  `address`).
- `UI_INHERITANCE_UNSAFE_GETRESOURCE`: a lookup of a constant name that starts with `/`, the same file for every
  subclass, is passed over, and the first other lookup of the class is judged.
- `IM_BAD_CHECK_FOR_ODD`: `x % 2 == 1` is dropped when the code shows that `x` is never negative: a counter that starts
  at 0 or more and only grows, a length or a size, a value a test before ruled out below 0, a masked or `>>>` one, and
  the result of `Random.nextInt(bound)`, `Math.max` with such a value or `Math.floorMod`.
- `ICAST_QUESTIONABLE_UNSIGNED_RIGHT_SHIFT`: only reported for a value that was a `byte` or `short` before the shift.
- `BSHIFT_WRONG_ADD_PRIORITY`: `x << (8 + y)` is dropped, since the parentheses show it is meant.
- `IM_AVERAGE_COMPUTATION_COULD_OVERFLOW`: dropped for two `char`, `short` or `byte` values, whose sum fits.
- `RV_NEGATING_RESULT_OF_COMPARETO`: dropped for a class of the JDK, whose result is never the smallest `int`, unless it is
  handed a comparator.
- `EQ_OVERRIDING_EQUALS_NOT_SYMMETRIC`: dropped for a class with a `canEqual` method, the usual way to keep it symmetric.
- `EC_UNRELATED_TYPES` and the other `equals` between unrelated types: dropped where a test
  expects it to be false in the same call, such as `assertFalse(a.equals(b), "text")` or `assert !a.equals(b)`.
- `GC_UNRELATED_TYPES`: dropped for a collection of `? super X`, which may hold anything above `X`, and where a test
  expects the call to be false.
- `HE_USE_OF_UNHASHABLE_CLASS`: dropped for an `IdentityHashMap`, which does not call `hashCode`.
- `EQ_ALWAYS_TRUE` and `EQ_ALWAYS_FALSE`: dropped when `equals` also returns something else, such as one that returns
  `false` only from a `catch`.
- `EQ_UNUSUAL`: dropped when `equals` hands its argument to a method of the project or an unknown one, which may test the
  class, or asks `Class.isInstance`.
- `LI_LAZY_INIT_STATIC` and `LI_LAZY_INIT_UPDATE_STATIC`: dropped when the write puts `null` in the field, the end of an
  object rather than its start.
- `LI_LAZY_INIT_STATIC`: also dropped for an `if (field == null)` block that only fills a `String`, boxed or enum field
  from a literal, a `System` property, a boxed `valueOf`/`parse*` of one, or a `get`, `getString`, `getInt`,
  `getLong`, `getBoolean` or `getProperty` with literal keys on a `Properties`, `PropertyResolver` or a type named
  `..Config`, `..Settings` or `..Properties`.
- `UWF_*` and `NP_UNWRITTEN_*`: dropped for a field whose name the code hands to a lookup by name, such as
  `AtomicReferenceFieldUpdater.newUpdater` or `getDeclaredField`, that generated code or a class of another language in
  the module stores into, or that is stored into on an object whose type the sources do not show. Dropped too in a
  class a framework fills: one with an annotation of JPA, JAXB, Jackson, Spring Data, picocli or
  `@ConfigurationProperties`, or one a Gson or Jackson mapper reads.
- `DP_DO_INSIDE_DO_PRIVILEGED` and `DP_CREATE_CLASSLOADER_INSIDE_DO_PRIVILEGED`: dropped when the module compiles
  for Java 17 or later, where the security manager is deprecated for removal.
- `PREDICTABLE_RANDOM`: also not reported when every number only picks a server (an index into a collection whose
  name ends in `servers`, `nodes`, `hosts` and the like) or draws a sample (compared with a `sampleRate`, `probability` and the like), even in a
  class or method named after a secret.
- `UNSAFE_HASH_EQUALS`: not reported when the expected value is read from a manifest or file metadata and neither
  side names a secret.

`languages/java/adapters/java-e2e/preset/security/java-preset-security.e2e.test.mts` (gated like the
other Java e2e tests) runs the plugin through Gradle on the `gradle-project` fixture and expects
exactly one `SQL_INJECTION_JPA` for a Jakarta `createQuery` built from a parameter, one
`SQL_INJECTION_SPRING_JDBC` for each Spring JDBC call whose query text a helper builds from a
parameter, nothing for the bound query, and no servlet cookie marker.

**Limits.** SpotBugs sees the project's classes without the dependency jars (the Kotlin preset
passes them in modules that apply the Kotlin plugin), because giving SpotBugs the classpath adds core `EI_EXPOSE_REP` reports on every
injected bean. Taint through Spring and Jakarta types is therefore tracked by method signature
only, and find-sec-bugs 1.14.0 knows the `javax.persistence` sinks but not `jakarta.persistence`,
so `languages/java/gradle/security/jakarta-sinks.txt` adds the Jakarta `EntityManager` query
methods as `SQL_INJECTION_JPA` sinks. Server-side request forgery through `RestTemplate`,
`RestClient` and `WebClient` is not in find-sec-bugs. Its custom sinks work for those methods, but
report every URL the analysis cannot trace, which includes a configured base URL
(`baseUrl(properties.baseUrl())`), the allowed form; so `pmd/SpringOutboundUrl` covers it instead.
`languages/java/gradle/security/spring-jdbc-sinks.txt` adds the
`NamedParameterJdbcTemplate` / `NamedParameterJdbcOperations` query methods and `JdbcClient.sql` as
`SQL_INJECTION_SPRING_JDBC` sinks (the plugin only knows `JdbcOperations`), so SQL built in a helper
and passed to the recommended APIs is reported, and `path-sinks.txt` adds `Path.of` as a path
traversal sink next to `Paths.get`. The sink files are given to the plugin joined by the platform
path separator. A query site that `pmd/SpringQueryConcatenation` also reports is shown once, as the
PMD finding, and the cipher patterns that say the same about one call (`CIPHER_INTEGRITY`,
`PADDING_ORACLE` next to `DES_USAGE`, `ECB_MODE`) are reduced to the most specific one. SQL text
that find-sec-bugs cannot see is constant (an `in (?, ?)` list joined from `nCopies`, a ternary of
two literals) is still reported when no PMD finding covers it; bind a collection as `in (:ids)` or
choose the column from a fixed set. Identity ignores the counters of lambdas and anonymous classes
(`lambda$run$3` is `lambda$run`), so an unrelated new lambda does not re-report old findings.
`IMPROPER_UNICODE` is reported at low priority. `CRLF_INJECTION_LOGS` (log forging) fails the run when the
logged value comes from outside the program: find-sec-bugs traced it from a request, or the logged statement
names a value nitpicker finds in the source: a parameter bound from the request or a message
(`@RequestParam`, `@RequestHeader`, `@RequestBody`, `@PathVariable`, `@Payload`, JAX-RS, Micronaut and Quarkus
parameters and the like), a text parameter of a request handler (`@GetMapping` and the other mappings) or of a
`@KafkaListener`, `@RabbitListener`, `@JmsListener` or similar method, a lambda parameter of a functional
`Consumer` or `Function` bean, a request, record or message object the method receives (`HttpServletRequest`,
`ConsumerRecord`, a messaging `Message`), a local assigned from one of those, or a parameter that a method of
the same file passes one of those to. That check makes up for taint find-sec-bugs loses on string
concatenation, on getters of a request body and on `jakarta.servlet` reads. Numbers, dates and broker headers
(`KafkaHeaders.*`) do not count. Other log arguments (internal ids, configuration values, columns) are not
reported, so a request value that reaches a log call through a class in another file is missed. When every
logging configuration of the project writes JSON (Logstash or ECS encoders, Log4j 2 JSON layouts, or Spring
Boot `logging.structured.format.console` outside a profile), the findings stay as notes that say so, since
the encoder escapes line breaks. Not detected: a view or response body
written from input in a `@ResponseBody` string, a value stored in a field and used later, and
taint that leaves the analyzed classes through a library call.

**What find-sec-bugs misses, as PMD rules.** Three checks the TypeScript and Python presets have
are not in the plugin, so `pmd-main-ruleset.xml` has them for main sources of every Java project
(Gradle and Maven, Spring or not):

| Rule                     | Reports                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                  | Allowed form                                                                                                 |
| ------------------------ | ------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------ | ------------------------------------------------------------------------------------------------------------ |
| `pmd/HttpWithoutTimeout` | `HttpClient.newHttpClient()` and an `HttpClient.newBuilder()` built without `connectTimeout` (unless every request the class sends with it has a limit), besides the request, connection and Apache and JAX-RS client forms listed under [Review rules](review-rules.md).                                                                                                                                                                                                                                                                                                | `HttpClient.newBuilder().connectTimeout(...)`, `HttpRequest.newBuilder(uri).timeout(Duration.ofSeconds(10))` |
| `pmd/WeakHmac`           | `Mac.getInstance` with `HmacMD5`, `HmacMD4` or `HmacMD2` (any case, also through a constant), Guava `Hashing.hmacMd5`, commons-codec `HmacUtils.hmacMd5*` and `HmacAlgorithms.HMAC_MD5`, and Bouncy Castle `new HMac(new MD5Digest())`. HMAC-SHA1 passes, as in the other presets: HMAC does not rest on collision resistance and protocols such as TOTP fix it.                                                                                                                                                                                                         | `Mac.getInstance("HmacSHA256")`, `Hashing.hmacSha256`, `HmacAlgorithms.HMAC_SHA_256`                         |
| `pmd/TlsVerificationOff` | Trust-all and accept-any-host objects from libraries, which the plugin does not see because they are not project classes: Netty `InsecureTrustManagerFactory`, Apache HttpClient 4 and 5 `NoopHostnameVerifier`, `AllowAllHostnameVerifier`, `ALLOW_ALL_HOSTNAME_VERIFIER`, `TrustAllStrategy` and `TrustSelfSignedStrategy`; a lambda that returns `true` as a `HostnameVerifier` or `TrustStrategy`; and `System.setProperty("jdk.internal.httpclient.disableHostnameVerification", ...)`. They are reported also inside an `if` on a flag or an environment variable. | A trust store holding the private CA, given to a `TrustManagerFactory` (or a Spring SSL bundle)              |

A trust-all `X509TrustManager` or `HostnameVerifier` class of the project, anonymous ones included,
is find-sec-bugs' `WEAK_TRUST_MANAGER` and `WEAK_HOSTNAME_VERIFIER`, so the PMD rule leaves classes
alone and each site is reported once. Test sources are not checked: a test server with a
self-signed certificate is normal there. `languages/java/adapters/java-e2e/fixtures/review-rules`
marks the reported and the allowed forms; `java-spring-review.e2e.test.mts` checks them on Gradle and
Maven.
