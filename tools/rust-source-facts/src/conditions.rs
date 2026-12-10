use syn::{Attribute, Expr, Lit, Meta, Token, punctuated::Punctuated};

pub fn predicate(meta: &Meta, testing: bool) -> Result<bool, String> {
    match meta {
        Meta::Path(path) => match path.get_ident().map(ToString::to_string).as_deref() {
            Some("unix" | "debug_assertions") => Ok(true),
            Some("windows") => Ok(false),
            Some("test") => Ok(testing),
            _ => Err("unsupported cfg flag".into()),
        },
        Meta::NameValue(value) => {
            let Expr::Lit(literal) = &value.value else {
                return Err("nonliteral cfg value".into());
            };
            let Lit::Str(value) = &literal.lit else {
                return Err("non-string cfg value".into());
            };
            let expected = match meta.path().get_ident().map(ToString::to_string).as_deref() {
                Some("target_os") => "linux",
                Some("target_arch") => "x86_64",
                Some("target_family") => "unix",
                Some("target_env") => "gnu",
                Some("target_pointer_width") => "64",
                _ => return Err("unsupported cfg key or feature selection".into()),
            };
            Ok(value.value() == expected)
        }
        Meta::List(list) => {
            let values = list
                .parse_args_with(Punctuated::<Meta, Token![,]>::parse_terminated)
                .map_err(|e| e.to_string())?;
            let selected = values
                .iter()
                .map(|value| predicate(value, testing))
                .collect::<Result<Vec<_>, _>>()?;
            match list.path.get_ident().map(ToString::to_string).as_deref() {
                Some("all") => Ok(selected.iter().all(|value| *value)),
                Some("any") => Ok(selected.iter().any(|value| *value)),
                Some("not") if selected.len() == 1 => Ok(!selected[0]),
                _ => Err("unsupported cfg operator or arity".into()),
            }
        }
    }
}

pub fn enabled(attributes: &[Attribute], testing: bool) -> Result<bool, String> {
    let mut active = true;
    for attribute in attributes {
        if attribute.path().is_ident("cfg") {
            active &= predicate(
                &attribute.parse_args::<Meta>().map_err(|e| e.to_string())?,
                testing,
            )?;
        } else if attribute.path().is_ident("cfg_attr") {
            return Err("cfg_attr requires an explicit expansion adapter".into());
        }
    }
    Ok(active)
}

pub fn item_attributes(item: &syn::Item) -> &[Attribute] {
    match item {
        syn::Item::Const(x) => &x.attrs,
        syn::Item::Enum(x) => &x.attrs,
        syn::Item::ExternCrate(x) => &x.attrs,
        syn::Item::Fn(x) => &x.attrs,
        syn::Item::ForeignMod(x) => &x.attrs,
        syn::Item::Impl(x) => &x.attrs,
        syn::Item::Macro(x) => &x.attrs,
        syn::Item::Mod(x) => &x.attrs,
        syn::Item::Static(x) => &x.attrs,
        syn::Item::Struct(x) => &x.attrs,
        syn::Item::Trait(x) => &x.attrs,
        syn::Item::TraitAlias(x) => &x.attrs,
        syn::Item::Type(x) => &x.attrs,
        syn::Item::Union(x) => &x.attrs,
        syn::Item::Use(x) => &x.attrs,
        _ => &[],
    }
}

pub fn expr_attributes(expr: &syn::Expr) -> &[Attribute] {
    match expr {
        Expr::Array(x) => &x.attrs,
        Expr::Assign(x) => &x.attrs,
        Expr::Async(x) => &x.attrs,
        Expr::Await(x) => &x.attrs,
        Expr::Binary(x) => &x.attrs,
        Expr::Block(x) => &x.attrs,
        Expr::Break(x) => &x.attrs,
        Expr::Call(x) => &x.attrs,
        Expr::Cast(x) => &x.attrs,
        Expr::Closure(x) => &x.attrs,
        Expr::Const(x) => &x.attrs,
        Expr::Continue(x) => &x.attrs,
        Expr::Field(x) => &x.attrs,
        Expr::ForLoop(x) => &x.attrs,
        Expr::Group(x) => &x.attrs,
        Expr::If(x) => &x.attrs,
        Expr::Index(x) => &x.attrs,
        Expr::Infer(x) => &x.attrs,
        Expr::Let(x) => &x.attrs,
        Expr::Lit(x) => &x.attrs,
        Expr::Loop(x) => &x.attrs,
        Expr::Macro(x) => &x.attrs,
        Expr::Match(x) => &x.attrs,
        Expr::MethodCall(x) => &x.attrs,
        Expr::Paren(x) => &x.attrs,
        Expr::Path(x) => &x.attrs,
        Expr::Range(x) => &x.attrs,
        Expr::RawAddr(x) => &x.attrs,
        Expr::Reference(x) => &x.attrs,
        Expr::Repeat(x) => &x.attrs,
        Expr::Return(x) => &x.attrs,
        Expr::Struct(x) => &x.attrs,
        Expr::Try(x) => &x.attrs,
        Expr::TryBlock(x) => &x.attrs,
        Expr::Tuple(x) => &x.attrs,
        Expr::Unary(x) => &x.attrs,
        Expr::Unsafe(x) => &x.attrs,
        Expr::While(x) => &x.attrs,
        Expr::Yield(x) => &x.attrs,
        _ => &[],
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn selected_cfg_is_explicit_and_unknown_flags_refuse() {
        assert!(predicate(&syn::parse_quote!(all(unix, target_os = "linux")), false).unwrap());
        assert!(!predicate(&syn::parse_quote!(all(windows, debug_assertions)), false).unwrap());
        assert!(predicate(&syn::parse_quote!(test), true).unwrap());
        assert!(!predicate(&syn::parse_quote!(test), false).unwrap());
        assert!(predicate(&syn::parse_quote!(feature = "unknown"), false).is_err());
    }
}
