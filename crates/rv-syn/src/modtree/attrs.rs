//! Attributes that decide how an item is treated: `#[path]`, `#[cfg(test)]`,
//! `#[test]` and the lints a function allows; counting the tests in code that is not shown and the lines
//! they take.

use rv_ir::TestSummary;
use syn::spanned::Spanned;
use syn::visit::Visit;

/// Lints named in `#[allow(..)]` and `#[expect(..)]`, e.g.
/// `clippy::too_many_arguments`; a `reason = ".."` is skipped.
pub(super) fn allowed_lints(attrs: &[syn::Attribute]) -> Vec<String> {
    let mut lints = Vec::new();
    for a in attrs {
        if !(a.path().is_ident("allow") || a.path().is_ident("expect")) {
            continue;
        }
        let _ = a.parse_nested_meta(|meta| {
            if meta.input.peek(syn::Token![=]) {
                let _: syn::Expr = meta.value()?.parse()?;
                return Ok(());
            }
            let path: Vec<String> = meta
                .path
                .segments
                .iter()
                .map(|s| s.ident.to_string())
                .collect();
            lints.push(path.join("::"));
            Ok(())
        });
    }
    lints
}

/// `outer` followed by the lints of `attrs` that are not in it yet.
pub(super) fn with_lints(outer: &[String], attrs: &[syn::Attribute]) -> Vec<String> {
    let mut lints = outer.to_vec();
    for l in allowed_lints(attrs) {
        if !lints.contains(&l) {
            lints.push(l);
        }
    }
    lints
}

/// The file named by `#[path = "..."]`.
pub(super) fn path_attr(attrs: &[syn::Attribute]) -> Option<String> {
    attrs.iter().find_map(|a| {
        if !a.path().is_ident("path") {
            return None;
        }
        let syn::Meta::NameValue(nv) = &a.meta else {
            return None;
        };
        match &nv.value {
            syn::Expr::Lit(syn::ExprLit {
                lit: syn::Lit::Str(s),
                ..
            }) => Some(s.value()),
            _ => None,
        }
    })
}

/// `#[cfg(test)]`, `#[cfg(all(test, ...))]` — but not `#[cfg(not(test))]`.
pub(super) fn is_cfg_test(attrs: &[syn::Attribute]) -> bool {
    attrs.iter().any(|a| {
        if !a.path().is_ident("cfg") {
            return false;
        }
        let syn::Meta::List(list) = &a.meta else {
            return false;
        };
        cfg_mentions_test(list.tokens.clone())
    })
}

fn cfg_mentions_test(tokens: proc_macro2::TokenStream) -> bool {
    let mut prev_not = false;
    for tt in tokens {
        match tt {
            proc_macro2::TokenTree::Ident(i) if i == "test" => return true,
            proc_macro2::TokenTree::Ident(i) => prev_not = i == "not",
            proc_macro2::TokenTree::Group(g) => {
                if !prev_not && cfg_mentions_test(g.stream()) {
                    return true;
                }
                prev_not = false;
            }
            _ => {}
        }
    }
    false
}

/// `#[test]`, `#[tokio::test]`, `#[rstest]`-free heuristic: last path segment is `test`.
pub(super) fn has_test_attr(attrs: &[syn::Attribute]) -> bool {
    attrs
        .iter()
        .any(|a| a.path().segments.last().is_some_and(|s| s.ident == "test"))
}

/// Whether a function with these attributes is shown in the tree. A test is
/// counted instead; other `#[cfg(test)]` code is left out.
pub(super) fn is_shown(attrs: &[syn::Attribute], tests: &mut TestSummary) -> bool {
    if has_test_attr(attrs) {
        tests.test_fns += 1;
        return false;
    }
    !is_cfg_test(attrs)
}

/// Number of `#[test]` functions in what `f` lets the counter visit.
pub(super) fn count_tests(f: impl FnOnce(&mut TestCounter)) -> u32 {
    let mut v = TestCounter(0);
    f(&mut v);
    v.0
}

pub(super) struct TestCounter(u32);

impl<'ast> Visit<'ast> for TestCounter {
    fn visit_item_fn(&mut self, f: &'ast syn::ItemFn) {
        if has_test_attr(&f.attrs) {
            self.0 += 1;
        }
        syn::visit::visit_item_fn(self, f);
    }

    fn visit_impl_item_fn(&mut self, f: &'ast syn::ImplItemFn) {
        if has_test_attr(&f.attrs) {
            self.0 += 1;
        }
        syn::visit::visit_impl_item_fn(self, f);
    }
}

/// Lines of a file taken by test-only items: everything that is
/// `#[cfg(test)]` (modules, functions, impls, imports, ...) and `#[test]`
/// functions, from the first attribute or doc comment to the end of the item.
/// A line is counted once.
pub(super) fn test_lines(ast: &syn::File) -> u32 {
    let mut v = TestLines(Vec::new());
    v.visit_file(ast);
    v.0.sort_unstable();
    let mut lines = 0;
    let mut counted = 0;
    for (start, end) in v.0 {
        let start = start.max(counted + 1);
        if start <= end {
            lines += end - start + 1;
            counted = end;
        }
    }
    lines as u32
}

/// First and last line of every test-only item, outermost items only.
struct TestLines(Vec<(usize, usize)>);

impl TestLines {
    /// Remember the lines of an item if it is test-only.
    fn test_only(&mut self, attrs: &[syn::Attribute], span: proc_macro2::Span) -> bool {
        let test = is_cfg_test(attrs) || has_test_attr(attrs);
        if test {
            self.0.push((span.start().line, span.end().line));
        }
        test
    }
}

impl<'ast> Visit<'ast> for TestLines {
    fn visit_item(&mut self, item: &'ast syn::Item) {
        if !self.test_only(item_attrs(item), item.span()) {
            syn::visit::visit_item(self, item);
        }
    }

    fn visit_impl_item_fn(&mut self, f: &'ast syn::ImplItemFn) {
        if !self.test_only(&f.attrs, f.span()) {
            syn::visit::visit_impl_item_fn(self, f);
        }
    }

    fn visit_trait_item_fn(&mut self, f: &'ast syn::TraitItemFn) {
        if !self.test_only(&f.attrs, f.span()) {
            syn::visit::visit_trait_item_fn(self, f);
        }
    }
}

fn item_attrs(item: &syn::Item) -> &[syn::Attribute] {
    match item {
        syn::Item::Const(syn::ItemConst { attrs, .. })
        | syn::Item::Enum(syn::ItemEnum { attrs, .. })
        | syn::Item::ExternCrate(syn::ItemExternCrate { attrs, .. })
        | syn::Item::Fn(syn::ItemFn { attrs, .. })
        | syn::Item::ForeignMod(syn::ItemForeignMod { attrs, .. })
        | syn::Item::Impl(syn::ItemImpl { attrs, .. })
        | syn::Item::Macro(syn::ItemMacro { attrs, .. })
        | syn::Item::Mod(syn::ItemMod { attrs, .. })
        | syn::Item::Static(syn::ItemStatic { attrs, .. })
        | syn::Item::Struct(syn::ItemStruct { attrs, .. })
        | syn::Item::Trait(syn::ItemTrait { attrs, .. })
        | syn::Item::TraitAlias(syn::ItemTraitAlias { attrs, .. })
        | syn::Item::Type(syn::ItemType { attrs, .. })
        | syn::Item::Union(syn::ItemUnion { attrs, .. })
        | syn::Item::Use(syn::ItemUse { attrs, .. }) => attrs,
        _ => &[],
    }
}
