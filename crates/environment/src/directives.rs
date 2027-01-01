use super::*;
// Evaluate a conservative subset of conditional compilation. A condition we
// cannot evaluate leaves both branches available to the static type scanner.
#[derive(Default)]
pub(super) struct Branches(Vec<Branch>);
struct Branch {
    parent: bool,
    taken: bool,
    active: bool,
}
impl Branches {
    fn enabled(&self) -> bool {
        self.0.last().is_none_or(|b| b.active)
    }
    pub fn skip(&mut self, line: &str, env: &mut Environment) -> bool {
        if !line.starts_with('#') {
            return !self.enabled();
        }
        let (cmd, arg) = line
            .split_once(char::is_whitespace)
            .map(|(k, v)| (k, v.trim()))
            .unwrap_or((line, ""));
        match cmd {
            "#if" | "#ifdef" | "#ifndef" => {
                let parent = self.enabled();
                let test = match cmd {
                    "#ifdef" => Some(env.defines.contains_key(arg)),
                    "#ifndef" => Some(!env.defines.contains_key(arg)),
                    _ => cond(arg, env),
                };
                self.0.push(Branch {
                    parent,
                    taken: test == Some(true),
                    active: parent && test != Some(false),
                });
            }
            "#else" | "#elif" => {
                if let Some(b) = self.0.last_mut() {
                    let test = if cmd == "#else" {
                        Some(true)
                    } else {
                        cond(arg, env)
                    };
                    b.active = b.parent && !b.taken && test != Some(false);
                    b.taken |= test == Some(true);
                }
            }
            "#endif" => {
                self.0.pop();
            }
            _ if !self.enabled() => {}
            "#define" => {
                let (name, v) = arg.split_once(char::is_whitespace).unwrap_or((arg, "1"));
                if ident(name) {
                    env.defines.insert(name.into(), v.trim().to_owned());
                } else if let Some((id, _)) = name.split_once('(')
                    && ident(id)
                {
                    env.defines
                        .entry(id.into())
                        .or_insert_with(|| id.to_owned());
                }
            }
            "#undef" => {
                env.defines.remove(arg);
            }
            _ => return false,
        }
        true
    }
}
fn cond(expr: &str, env: &Environment) -> Option<bool> {
    expression(expr, env, 0)
}
fn expression(expr: &str, env: &Environment, depth: u8) -> Option<bool> {
    let s = expr.trim();
    if depth > 48 || s.is_empty() || s.contains(['"', '\'']) {
        return None;
    }
    // Split only at the outermost operator. Unknown operands still permit
    // short-circuit evaluation of true disjunctions and false conjunctions.
    let mut nesting = 0u32;
    let mut and = None;
    let mut or = None;
    for (i, c) in s.bytes().enumerate() {
        match c {
            b'(' => nesting += 1,
            b')' => nesting = nesting.checked_sub(1)?,
            b'|' if nesting == 0 && s.as_bytes().get(i + 1) == Some(&b'|') => or = Some(i),
            b'&' if nesting == 0 && s.as_bytes().get(i + 1) == Some(&b'&') => and = Some(i),
            _ => {}
        }
    }
    if nesting != 0 {
        return None;
    }
    if let Some(i) = or.or(and) {
        let decisive = or.is_some();
        let a = expression(&s[..i], env, depth + 1);
        if a == Some(decisive) {
            return a;
        }
        let b = expression(&s[i + 2..], env, depth + 1);
        return if b == Some(decisive) || a.is_some() {
            b
        } else {
            None
        };
    }
    if let Some(inner) = s.strip_prefix('(').and_then(|v| v.strip_suffix(')')) {
        return expression(inner, env, depth + 1);
    }
    if let Some(tail) = s.strip_prefix('!') {
        return expression(tail, env, depth + 1).map(|v| !v);
    }
    let value = if let Some(name) = s
        .strip_prefix("defined")
        .map(str::trim_start)
        .and_then(|v| v.strip_prefix('('))
        .and_then(|v| v.strip_suffix(')'))
        .map(str::trim)
        .filter(|v| ident(v))
    {
        env.defines.contains_key(name)
    } else {
        env.defines
            .get(s)
            .map_or(s, String::as_str)
            .parse::<i64>()
            .ok()?
            != 0
    };
    Some(value)
}
pub(super) fn uncomment(s: &str) -> &str {
    let Some(start) = s.find("//") else { return s };
    if !s[..start].contains(['"', '\'']) {
        return &s[..start];
    }
    let mut quote = 0;
    let mut escaped = false;
    for (i, c) in s.bytes().enumerate() {
        if escaped {
            escaped = false;
            continue;
        }
        match c {
            b'\\' => escaped = true,
            b'"' | b'\'' if quote == 0 => quote = c,
            b'"' | b'\'' if quote == c => quote = 0,
            b'/' if quote == 0 && s.as_bytes().get(i + 1) == Some(&b'/') => return &s[..i],
            _ => {}
        }
    }
    s
}
#[test]
fn compound_conditions() {
    let mut env = Environment::default();
    env.defines.insert("A".into(), "1".into());
    for (s, value) in [
        ("!defined(B) && (0 || defined (A))", Some(true)),
        ("1 || 0 && 0", Some(true)),
        ("(1 || 0) && 0", Some(false)),
        ("unknown && 0", Some(false)),
        ("unknown || 1", Some(true)),
        ("!defined(A) || unknown", None),
        ("(unknown || 0", None),
    ] {
        assert_eq!(cond(s, &env), value, "{s}");
    }
}
#[test]
fn nested_conditions_and_urls() {
    let mut env = Environment::default();
    let mut stack = Branches::default();
    for line in [
        "#define TEST",
        "#ifdef TEST",
        "#if 0",
        "#define SIZE 1",
        "#elif defined(TEST)",
        "#define SIZE 64",
        "#else",
        "#define SIZE 2",
        "#endif",
        "#endif",
        "#undef TEST",
    ] {
        assert!(stack.skip(line, &mut env));
    }
    assert_eq!(env.defines["SIZE"], "64");
    assert!(!env.defines.contains_key("TEST"));
    assert_eq!(
        uncomment(r#"name = "https://example.test/" // note"#).trim(),
        r#"name = "https://example.test/""#
    );
}
pub(super) fn pair(s: &str) -> Option<(&str, &str)> {
    let mut depth = 0usize;
    let mut quote = 0;
    let mut escaped = false;
    for (i, c) in s.bytes().enumerate() {
        if escaped {
            escaped = false;
            continue;
        }
        match c {
            b'\\' => escaped = true,
            b'"' | b'\'' if quote == 0 => quote = c,
            b'"' | b'\'' if quote == c => quote = 0,
            _ if quote != 0 => {}
            b'(' | b'[' | b'{' => depth += 1,
            b')' | b']' | b'}' => depth = depth.checked_sub(1)?,
            b',' if depth == 0 => return Some((s[..i].trim(), s[i + 1..].trim())),
            _ => {}
        }
    }
    None
}
#[test]
fn references_and_switches() {
    let mut env = Environment::default();
    env.types
        .entry("/obj/source".into())
        .or_default()
        .insert("name".into(), "\"A, B\"".into());
    let mut a = Atom::new("/obj/other");
    a.set("name", Some("MAP_SWITCH(list(1,2), /obj/source::name)"));
    assert_eq!(env.value(&a, "name"), Some("A, B"));
    assert_eq!(env.alternate(&a, "name"), Some("list(1,2)"));
}
