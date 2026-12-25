//! `typeormWrite`: a TypeORM `delete(key)` or `update(key, data)` per item, by the item's primary key or by a
//! `where` object keyed by the item, that one statement with `In(part)` can do for a chunk of keys.
use super::WriteSite;
use crate::typescript::rules::io_loops::batch::Ask;
use crate::typescript::rules::io_loops::batch::lookups::plan::is_item_chain;
use crate::typescript::rules::io_loops::batch::loops::invariants::is_invariant;
use crate::typescript::rules::io_loops::batch::orm::Orm;
use crate::typescript::rules::io_loops::batch::orm::project_files::is_modern_typeorm;
use crate::typescript::rules::io_loops::batch::text::spliced;
use crate::typescript::rules::support::view::Node;

pub struct TypeormWrite<'v> {
    pub key_expression: Node<'v>,
    call: Node<'v>,
    replaced: Node<'v>,
    key_name: String,
    whole: bool,
}

impl TypeormWrite<'_> {
    /// The call with the key replaced by `In(part)`.
    pub fn call_text(&self, text: &str, part: &str) -> String {
        let name = &self.key_name;
        let replacement = if self.whole {
            format!("{{ {name}: In({part}) }}")
        } else {
            format!("{name}: In({part})")
        };
        spliced(
            text,
            (self.call.start(), self.call.end()),
            &[((self.replaced.start(), self.replaced.end()), replacement)],
        )
    }
}

impl<'v> Ask<'_, '_, 'v> {
    fn keyed_of(&self, site: &WriteSite<'_, 'v>, argument: Node<'v>) -> Option<TypeormWrite<'v>> {
        if argument.is("SpreadElement") {
            return None;
        }
        if argument.is("ObjectExpression") {
            let keyed = self.keyed_where(site.found, &site.repeated, Some(argument))?;
            return Some(TypeormWrite {
                key_expression: keyed.key_expression,
                call: site.call,
                replaced: keyed.key_property,
                key_name: keyed.key_name,
                whole: false,
            });
        }
        if !is_item_chain(argument, &site.found.item) {
            return None;
        }
        let key_name = self.types.borrow_mut().primary_property(site.orm.entity.as_ref()?)?;
        Some(TypeormWrite {
            key_expression: argument,
            call: site.call,
            replaced: argument,
            key_name,
            whole: true,
        })
    }

    /// `typeormWrite`.
    pub fn typeorm_write(&self, site: &WriteSite<'_, 'v>) -> Option<TypeormWrite<'v>> {
        let arguments = site.call.list("arguments");
        let count = match site.orm.method.as_str() {
            "delete" => 1,
            "update" => 2,
            _ => return None,
        };
        let entity = site.orm.entity.as_ref().filter(|_| site.orm.orm == Orm::Typeorm)?;
        let argument = arguments.first().copied().flatten()?;
        if count != arguments.len() || !is_modern_typeorm(site.orm.version.as_deref()) {
            return None;
        }
        let unique_keys = self.has_unique_keys(site.found.iterable);
        let blocked = {
            let mut types = self.types.borrow_mut();
            types.is_self_referencing(entity) || types.has_per_row_effects(entity, unique_keys)
        };
        if blocked {
            return None;
        }
        let keyed = self.keyed_of(site, argument);
        let column = keyed
            .as_ref()
            .and_then(|keyed| self.key_column(site.orm, &keyed.key_name));
        let data = arguments.get(1).copied().flatten();
        let data_fits =
            data.is_none_or(|data| !data.is("SpreadElement") && is_invariant(self.scopes, data, &site.repeated));
        let (keyed, column) = (keyed?, column?);
        let fits = data_fits && column.comparable && Some(column.scalar) == self.scalar_of(keyed.key_expression);
        fits.then_some(keyed)
    }
}
