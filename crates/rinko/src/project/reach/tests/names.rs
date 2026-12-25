//! `#[derive(Names)]`, with all that serde's `Deserialize` has inside: a type, an
//! `impl` and functions that do not name the type it is for.

use proc_macro::{TokenStream, TokenTree};

#[proc_macro_derive(Names, attributes(names))]
pub fn names(input: TokenStream) -> TokenStream {
    let tokens: Vec<TokenTree> = input.into_iter().collect();
    let at = tokens.iter().position(|token| token.to_string() == "struct").unwrap();
    let ty = tokens[at + 1].to_string();
    let Some(TokenTree::Group(fields)) = tokens.last() else { panic!("a struct with `{{ … }}`") };
    let inside: Vec<String> = fields.stream().into_iter().map(|token| token.to_string()).collect();
    let fields: Vec<&String> = inside.windows(2).filter(|two| two[1] == ":").map(|two| &two[0]).collect();
    let variants: String = fields.iter().map(|field| format!("{field}, ")).collect();
    let arms: String = fields.iter().map(|field| format!("{field:?} => Field::{field}, ")).collect();
    format!(
        "const _: () = {{
            #[automatically_derived]
            impl crate::Named for {ty} {{
                fn place(name: &str) -> usize {{
                    #[allow(non_camel_case_types)]
                    enum Field {{ {variants} Other }}
                    struct Finder;
                    impl crate::Find for Finder {{
                        type Found = Field;
                        fn find(&self, name: &str) -> Field {{
                            match name {{ {arms} _ => Field::Other }}
                        }}
                    }}
                    crate::found(Finder, name) as usize
                }}
            }}
        }};"
    )
    .parse()
    .unwrap()
}
