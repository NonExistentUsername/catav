//! `include/catav.h` is written by hand (cbindgen's license is outside the spec's list), so this
//! keeps it in step with `src/`: every exported function and `#[repr(C)]` struct is declared in
//! the header with the same types, field for field, and the header declares nothing else.

use std::collections::BTreeMap;
use std::fs;
use std::path::Path;

/// A function's C return type and parameter types, or a struct's fields (`name type`), each
/// type written without spaces (`const char *` is `constchar*`).
type Signatures = BTreeMap<String, Vec<String>>;

#[derive(Default, Debug)]
struct Declarations {
    functions: Signatures,
    structs: Signatures,
    /// Types the header names but doesn't lay out (`typedef struct X X;`), or the Rust types
    /// exports point to that aren't `#[repr(C)]`.
    opaque: Vec<String>,
}

fn crate_dir() -> &'static Path {
    Path::new(env!("CARGO_MANIFEST_DIR"))
}

#[test]
fn the_header_declares_every_export() {
    let header = parse_header(&fs::read_to_string(crate_dir().join("include/catav.h")).unwrap());
    let rust = parse_rust_sources(&crate_dir().join("src"));
    assert!(
        rust.functions.len() >= 21,
        "the Live cat functions: {:?}",
        rust.functions.keys()
    );
    assert_eq!(
        header.functions, rust.functions,
        "functions: header (left) vs src (right)"
    );
    assert_eq!(
        header.structs, rust.structs,
        "structs: header (left) vs src (right)"
    );
    assert_eq!(
        header.opaque, rust.opaque,
        "opaque types: header (left) vs src (right)"
    );
}

/// The parsers themselves: a declaration each way, with a type the other side lacks.
#[test]
fn a_drifted_declaration_is_caught() {
    let header = parse_header(
        "typedef struct Thing Thing;\n\
         typedef struct { uint8_t kind; double at; } Ev; /* a note; with ( */\n\
         bool catav_x(Thing *t, const char *json, Ev e);",
    );
    let rust = parse_rust(
        "#[repr(C)]\n#[derive(Clone, Copy)]\npub struct Ev {\n    pub kind: u8,\n    pub at: f32,\n}\n\
         pub struct Thing;\n\
         /// Doc mentioning extern \"C\" fn ghost(\n\
         #[unsafe(no_mangle)]\npub unsafe extern \"C\" fn catav_x(\n    t: *mut Thing,\n    json: *const c_char,\n    e: Ev,\n) -> bool {\n}\n",
    );
    assert_eq!(
        header.functions["catav_x"],
        ["bool", "Thing*", "constchar*", "Ev"]
    );
    assert_eq!(header.functions, rust.functions);
    assert_eq!(header.opaque, rust.opaque);
    assert_eq!(header.structs["Ev"], ["kind uint8_t", "at double"]);
    assert_ne!(header.structs, rust.structs, "f32 is not double");
}

// MARK: - The header

fn parse_header(text: &str) -> Declarations {
    let text = strip_c_comments(text);
    let text: String = text
        .lines()
        .filter(|l| !l.trim_start().starts_with('#'))
        .collect::<Vec<_>>()
        .join(" ");
    let mut d = Declarations::default();
    let mut rest = text.as_str();
    let mut statements = String::new();
    // Struct bodies first: their fields end in `;` too.
    while let Some(start) = rest.find("typedef struct {") {
        statements.push_str(&rest[..start]);
        let body_start = start + "typedef struct {".len();
        let close = body_start + rest[body_start..].find('}').expect("a closing brace");
        let end = close + rest[close..].find(';').expect("a `;` after the struct");
        let name = rest[close + 1..end].trim().to_string();
        let fields = rest[body_start..close]
            .split(';')
            .map(str::trim)
            .filter(|f| !f.is_empty())
            .map(|f| {
                let (ty, name) = split_c_declarator(f);
                format!("{name} {ty}")
            })
            .collect();
        d.structs.insert(name, fields);
        rest = &rest[end + 1..];
    }
    statements.push_str(rest);
    for statement in statements
        .split(';')
        .map(str::trim)
        .filter(|s| !s.is_empty())
    {
        if let Some(opaque) = statement.strip_prefix("typedef struct ") {
            let mut words = opaque.split_whitespace();
            let (tag, name) = (words.next().unwrap(), words.next().unwrap());
            assert_eq!(tag, name, "{statement}");
            d.opaque.push(name.to_string());
            continue;
        }
        let open = statement.find('(').expect("a function declaration");
        let close = statement.rfind(')').expect("a closing parenthesis");
        let (ret, name) = split_c_declarator(&statement[..open]);
        let mut types = vec![ret];
        let params = statement[open + 1..close].trim();
        if params != "void" && !params.is_empty() {
            types.extend(params.split(',').map(|p| split_c_declarator(p).0));
        }
        d.functions.insert(name, types);
    }
    d.opaque.sort();
    d
}

fn strip_c_comments(text: &str) -> String {
    let mut out = String::new();
    let mut rest = text;
    while let Some(start) = rest.find("/*") {
        out.push_str(&rest[..start]);
        let end = rest[start..].find("*/").expect("a closed comment");
        rest = &rest[start + end + 2..];
    }
    out.push_str(rest);
    out.lines()
        .map(|l| l.split("//").next().unwrap())
        .collect::<Vec<_>>()
        .join("\n")
}

/// `const char *name` as (`constchar*`, `name`).
fn split_c_declarator(decl: &str) -> (String, String) {
    let decl = decl.trim();
    let name_start = decl
        .rfind(|c: char| !(c.is_alphanumeric() || c == '_'))
        .map_or(0, |i| i + 1);
    let ty: String = decl[..name_start]
        .chars()
        .filter(|c| !c.is_whitespace())
        .collect();
    (ty, decl[name_start..].to_string())
}

// MARK: - The Rust sources

fn parse_rust_sources(dir: &Path) -> Declarations {
    let mut source = String::new();
    let mut files: Vec<_> = fs::read_dir(dir)
        .unwrap()
        .map(|e| e.unwrap().path())
        .collect();
    files.sort();
    for file in files {
        if file.extension().is_some_and(|e| e == "rs") {
            source.push_str(&fs::read_to_string(&file).unwrap());
            source.push('\n');
        }
    }
    parse_rust(&source)
}

fn parse_rust(source: &str) -> Declarations {
    let code: String = source
        .lines()
        .filter(|l| !l.trim_start().starts_with("//"))
        .collect::<Vec<_>>()
        .join("\n");
    let mut d = Declarations::default();

    for (at, _) in code.match_indices("extern \"C\" fn ") {
        let rest = &code[at + "extern \"C\" fn ".len()..];
        let open = rest.find('(').unwrap();
        let name = rest[..open].trim().to_string();
        let close = open + matching_paren(&rest[open..]);
        let mut types = vec![];
        let after = rest[close + 1..].split('{').next().unwrap().trim();
        types.push(match after.strip_prefix("->") {
            Some(ret) => c_type(ret),
            None => "void".to_string(),
        });
        for param in rest[open + 1..close]
            .split(',')
            .map(str::trim)
            .filter(|p| !p.is_empty())
        {
            let (_, ty) = param.split_once(':').expect("`name: Type`");
            types.push(c_type(ty));
        }
        d.functions.insert(name, types);
    }

    for (at, _) in code.match_indices("#[repr(C)]") {
        let rest = &code[at..];
        let start = rest.find("struct ").unwrap() + "struct ".len();
        let open = start + rest[start..].find('{').unwrap();
        let name = rest[start..open].trim().to_string();
        let close = open + rest[open..].find('}').unwrap();
        let fields = rest[open + 1..close]
            .split(',')
            .map(str::trim)
            .filter(|f| !f.is_empty())
            .map(|f| {
                let (name, ty) = f.trim_start_matches("pub ").split_once(':').unwrap();
                format!("{} {}", name.trim(), c_type(ty))
            })
            .collect();
        d.structs.insert(name, fields);
    }

    // The other types the exports point to are opaque to C.
    let mut named: Vec<String> = d
        .functions
        .values()
        .flatten()
        .map(|t| {
            t.trim_start_matches("const")
                .trim_end_matches('*')
                .to_string()
        })
        .filter(|t| t.starts_with(|c: char| c.is_ascii_uppercase()))
        .filter(|t| !d.structs.contains_key(t))
        .collect();
    named.sort();
    named.dedup();
    for name in &named {
        assert!(
            code.contains(&format!("pub struct {name}")),
            "{name} isn't a struct of src/"
        );
    }
    d.opaque = named;
    d
}

/// The index of the `)` closing the `(` that `s` starts with.
fn matching_paren(s: &str) -> usize {
    let mut depth = 0;
    for (i, c) in s.char_indices() {
        match c {
            '(' => depth += 1,
            ')' => {
                depth -= 1;
                if depth == 0 {
                    return i;
                }
            }
            _ => {}
        }
    }
    panic!("unbalanced parentheses: {s}")
}

/// A Rust FFI type as C writes it, without spaces.
fn c_type(rust: &str) -> String {
    let t = rust.trim();
    if let Some(pointee) = t.strip_prefix("*mut ") {
        return format!("{}*", c_type(pointee));
    }
    if let Some(pointee) = t.strip_prefix("*const ") {
        return format!("const{}*", c_type(pointee));
    }
    let last = t.rsplit("::").next().unwrap();
    match last {
        "bool" => "bool",
        "f32" => "float",
        "f64" => "double",
        "u8" => "uint8_t",
        "u16" => "uint16_t",
        "u32" => "uint32_t",
        "u64" => "uint64_t",
        "i32" => "int32_t",
        "usize" => "size_t",
        "c_char" => "char",
        other => other,
    }
    .to_string()
}
