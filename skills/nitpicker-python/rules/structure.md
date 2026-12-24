# Size and dependencies

Part of the [nitpicker-python](../SKILL.md) skill. Write these forms from the start; the gate is a backstop.

- A function stays within 50 lines, 15 statements, 2 levels of control nesting and 3 parameters;
  past 3 parameters, pass a frozen dataclass. A `lambda` is a function of its own with the same
  limits, counted on its own and not toward the function around it. Complex code needs tests: the
  CRAP score of a function must stay below 9.
- Each `if`, loop, `match` and `except` handler adds a nesting level; an `elif` adds none. Return
  early, look the value up in a dict, or move a branch into a helper.
- A new clone of at least 5 lines and 50 tokens (`duplicate-clone`) fails: extract a function, also when the copy has other names and literals. A function proved to copy another (`near-duplicate`: the same tree apart from renamed locals, up to 4 changed values, a shared run of 3 or more statements, or the same logic written another way, such as a loop and the call that replaces it) fails too: extract one function with the changed values as parameters, and a type variable or a shared base type where annotations changed. A condition that the guards before it already decide (`decided-condition`: `if count > 20:` after `if count > 10: return`) fails: remove it, or fix the condition you meant. A condition with an exactly equivalent shorter form (`shorter-condition`: `n > 3 and n > 5` is `n > 5`, `(a and b) or (a and not b)` is `a`) fails: write the printed form. Two arms of an `if`/`elif` chain with the same body (`duplicate-branch`, also when they are not adjacent) fail: merge them. `text.find(x) > 0` misses a match at index 0 (`result-slip`): test `>= 0` or use `in`. A
  package must not depend on a less stable one (`stability-direction`).
- A class has at most 20 methods and 10 fields, and at most 3 project base classes above it
  (`Exception` or `models.Model` add none). A package sits at most 4 levels below the root package. Modules and packages must not import
  each other in a cycle, and production code imports only from the source roots. When a package's `__init__.py` lists a name in `__all__`,
  code outside the package imports it from the package (`from shop.billing import Invoice`), not from the module inside it.
- A module stays within 300 lines (a test module 500) and a line within 120 characters. A folder
  holds at most 6 modules and 6 test modules directly: group the rest into packages by what they do.
- Dependencies: every package production code imports is a production dependency of the project
  (pyproject, Pipfile, requirements or setup.cfg); test-only packages go in a dev group; remove a
  dependency nothing uses.
- Values in an LDAP filter go through `escape_filter_chars` (`ldap3.utils.conv`, `ldap.filter`) or `filter_format`; a SCIM filter value is quoted and escaped (`json.dumps(value)`) (`filter-unescaped-value`).
- DataLoader batch functions return one entry per key in the order of the keys: `[by_id.get(key) for key in keys]` (`None` for a missing row), never `by_id[key]`, `[]` or the rows as they come (`dataloader-batch-result`).
- Airflow operators: `__init__` only assigns a parameter named in `template_fields` (`self.sql_params = sql_params`); validate, default and convert it in `execute()` (`templated-field-used-in-init`).
