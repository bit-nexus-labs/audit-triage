use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::{fs, io};
use syn::{punctuated::Punctuated, spanned::Spanned, visit::Visit, Token};

/// Words that make an identifier "money-like" (matched as lowercase substrings).
/// A heuristic: it will misfire on names such as `feed` or `coffee` (DECISIONS.md, D10).
const MONEY_WORDS: [&str; 9] = [
    "amount", "lamport", "balance", "fee", "price", "reward", "stake", "supply", "payout",
];

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug)]
pub enum Rule {
    R1,
    R2,
    R3,
}

impl Rule {
    pub fn id(self) -> &'static str {
        ["R1", "R2", "R3"][self as usize]
    }
    pub fn message(self) -> &'static str {
        match self {
            Self::R1 => "may panic",
            Self::R2 => "unchecked arithmetic",
            Self::R3 => "account without CHECK comment",
        }
    }
}

pub type Finding = (usize, Rule);

/// Where a finding sits, as seen by the parser.
#[derive(Clone, Debug, PartialEq, Eq, Default)]
pub struct Context {
    /// Innermost function that contains the finding, if any.
    pub fn_name: Option<String>,
    /// A `pub fn` inside a `#[program]` module: an Anchor instruction handler.
    pub is_handler: bool,
    /// An identifier in the flagged expression looks like money.
    pub money_name: bool,
}

/// A finding with its context.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Located {
    pub line: usize,
    pub rule: Rule,
    pub context: Context,
}

/// Collects every `.rs` file under `p` (or `p` itself if it is a file), skipping
/// `target` and hidden directories.
pub fn collect_rs_files(p: &Path, out: &mut Vec<PathBuf>) -> io::Result<()> {
    if p.is_file() {
        out.push(p.to_path_buf());
    } else {
        for e in fs::read_dir(p)? {
            let p = e?.path();
            let s = p.file_name().and_then(|n| n.to_str()).unwrap_or("");
            if p.is_dir() && s != "target" && !s.starts_with('.') {
                collect_rs_files(&p, out)?;
            } else if p.extension().is_some_and(|e| e == "rs") {
                out.push(p);
            }
        }
    }
    Ok(())
}

#[derive(Default)]
struct Idents(Vec<String>);

impl<'ast> Visit<'ast> for Idents {
    fn visit_ident(&mut self, i: &'ast syn::Ident) {
        self.0.push(i.to_string().to_lowercase());
    }
}

impl Idents {
    fn has_money(&self) -> bool {
        self.0
            .iter()
            .any(|s| MONEY_WORDS.iter().any(|w| s.contains(w)))
    }
}

fn is_const(e: &syn::Expr) -> bool {
    match e {
        syn::Expr::Lit(_) => true,
        syn::Expr::Paren(p) => is_const(&p.expr),
        syn::Expr::Path(p) => p.path.segments.last().is_some_and(|s| {
            let s = s.ident.to_string();
            s.chars().any(char::is_uppercase) && !s.chars().any(char::is_lowercase)
        }),
        _ => false,
    }
}

fn is_test(a: &syn::Attribute) -> bool {
    a.path().is_ident("test")
        || matches!(&a.meta, syn::Meta::List(l) if l.path.is_ident("cfg") && l.tokens.to_string() == "test")
}

fn has_check(f: &syn::Field) -> bool {
    f.attrs.iter().any(|a| {
        a.path().is_ident("doc")
            && match &a.meta {
                syn::Meta::NameValue(nv) => matches!(&nv.value, syn::Expr::Lit(syn::ExprLit { lit: syn::Lit::Str(s), .. }) if s.value().trim().starts_with("CHECK:")),
                _ => false,
            }
    })
}

struct FnCtx {
    name: String,
    is_handler: bool,
}

#[derive(Default)]
struct Linter {
    found: BTreeMap<(usize, Rule), Context>,
    current: Option<FnCtx>,
    in_program: bool,
}

impl Linter {
    fn record(&mut self, line: usize, rule: Rule, money: bool) {
        let (fn_name, is_handler) = match &self.current {
            Some(f) => (Some(f.name.clone()), f.is_handler),
            None => (None, false),
        };
        let c = self.found.entry((line, rule)).or_insert(Context {
            fn_name,
            is_handler,
            money_name: false,
        });
        c.money_name |= money;
    }
}

impl<'ast> Visit<'ast> for Linter {
    fn visit_expr_method_call(&mut self, i: &'ast syn::ExprMethodCall) {
        if i.method == "unwrap" || i.method == "expect" {
            let mut ids = Idents::default();
            ids.visit_expr_method_call(i);
            self.record(i.method.span().start().line, Rule::R1, ids.has_money());
        }
        syn::visit::visit_expr_method_call(self, i);
    }

    fn visit_expr_binary(&mut self, i: &'ast syn::ExprBinary) {
        let op = &i.op;
        use syn::BinOp::*;
        if matches!(
            op,
            Add(_) | Sub(_) | Mul(_) | AddAssign(_) | SubAssign(_) | MulAssign(_)
        ) && !(is_const(&i.left) && is_const(&i.right))
        {
            let mut ids = Idents::default();
            ids.visit_expr_binary(i);
            self.record(op.span().start().line, Rule::R2, ids.has_money());
        }
        syn::visit::visit_expr_binary(self, i);
    }

    fn visit_macro(&mut self, m: &'ast syn::Macro) {
        let skip = [
            "msg", "println", "print", "eprintln", "eprint", "format", "write", "writeln", "dbg",
            "info", "debug", "warn", "error", "trace",
        ];
        let name = m.path.segments.last().map(|s| s.ident.to_string());
        if name.as_deref().is_some_and(|s| skip.contains(&s)) {
            return;
        }
        if let Ok(es) = m.parse_body_with(Punctuated::<syn::Expr, Token![,]>::parse_terminated) {
            es.iter().for_each(|e| self.visit_expr(e));
        }
    }

    fn visit_item_struct(&mut self, s: &'ast syn::ItemStruct) {
        let mut acc = false;
        for a in s.attrs.iter().filter(|a| a.path().is_ident("derive")) {
            let _ = a.parse_nested_meta(|m| {
                acc |= m.path.is_ident("Accounts");
                Ok(())
            });
        }
        if acc {
            for f in &s.fields {
                let is_acc = matches!(&f.ty, syn::Type::Path(p) if p.path.segments.last().is_some_and(|s| s.ident == "AccountInfo" || s.ident == "UncheckedAccount"));
                if is_acc && !has_check(f) {
                    let money = f.ident.as_ref().is_some_and(|n| {
                        let n = n.to_string().to_lowercase();
                        MONEY_WORDS.iter().any(|w| n.contains(w))
                    });
                    self.record(f.ty.span().start().line, Rule::R3, money);
                }
            }
        }
        syn::visit::visit_item_struct(self, s);
    }

    fn visit_item_mod(&mut self, m: &'ast syn::ItemMod) {
        if m.attrs.iter().any(is_test) {
            return;
        }
        let was = self.in_program;
        self.in_program |= m.attrs.iter().any(|a| a.path().is_ident("program"));
        syn::visit::visit_item_mod(self, m);
        self.in_program = was;
    }

    fn visit_item_fn(&mut self, f: &'ast syn::ItemFn) {
        if f.attrs.iter().any(is_test) {
            return;
        }
        let is_handler = self.in_program && matches!(f.vis, syn::Visibility::Public(_));
        let outer = self.current.replace(FnCtx {
            name: f.sig.ident.to_string(),
            is_handler,
        });
        syn::visit::visit_item_fn(self, f);
        self.current = outer;
    }
}

fn run(src: &str) -> Result<BTreeMap<(usize, Rule), Context>, syn::Error> {
    let file = syn::parse_str::<syn::File>(src)?;
    let mut l = Linter::default();
    l.visit_file(&file);
    Ok(l.found)
}

pub fn lint_source(src: &str) -> Result<BTreeSet<(usize, Rule)>, syn::Error> {
    Ok(run(src)?.into_keys().collect())
}

/// Same findings as [`lint_source`], each with its [`Context`], ordered by line then rule.
pub fn lint_source_with_context(src: &str) -> Result<Vec<Located>, syn::Error> {
    Ok(run(src)?
        .into_iter()
        .map(|((line, rule), context)| Located {
            line,
            rule,
            context,
        })
        .collect())
}

#[cfg(test)]
mod tests {
    use super::*;
    use Rule::*;

    const SRC: &str = "fn f() {\nx.unwrap();\ny.expect(\"\");\nz.unwrap_or(0); let s = \"x.unwrap() + 1\"; // x.unwrap() + 1\nlet _ = x+y;\nlet _ = x\n + y;\nx += 1; let _ = FEE + 5; let _ = 1 + 2;\nx.checked_add(1); y.wrapping_add(2); msg!(\"{}\", a + b); require!(a + b > 1, E); let _ = a + b + c;\n}\n#[derive(Accounts)] struct S { a: AccountInfo,\n/// CHECK: ok\nb: AccountInfo }\nstruct N { c: AccountInfo }\n#[cfg(test)] mod t { fn f() { x.unwrap(); } }\n#[test] fn t2() { a + b; }";

    #[test]
    fn test_rules() {
        let res = lint_source(SRC).unwrap();
        let r = [(2, R1), (3, R1), (5, R2), (7, R2), (8, R2), (9, R2)];
        let exp: BTreeSet<_> = r.into_iter().chain([(11, R3)]).collect();
        assert_eq!(res, exp);
        assert!(lint_source("fn (").is_err());
    }

    #[test]
    fn test_context() {
        let src = "#[program] mod p {\n pub fn dep(a: u64) {\n  bal += amount;\n  n += 1;\n }\n fn helper() { x.unwrap(); }\n}\nfn free(i: u64) { i + 1; }";
        let got = lint_source_with_context(src).unwrap();
        let find = |line| got.iter().find(|l| l.line == line).unwrap().context.clone();
        let c3 = find(3);
        assert_eq!(c3.fn_name.as_deref(), Some("dep"));
        assert!(c3.is_handler && c3.money_name);
        let c4 = find(4);
        assert!(c4.is_handler && !c4.money_name);
        assert!(!find(6).is_handler);
        let c8 = find(8);
        assert_eq!(c8.fn_name.as_deref(), Some("free"));
        assert!(!c8.is_handler && !c8.money_name);
    }
}
