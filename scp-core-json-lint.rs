// scp-core-json-lint — dev-support lint for the JSON input of
// stellar-core's offline `check-quorum-intersection` command.
//
// Why this exists: the command's input format and its edge behaviour
// are not spelled out in the Stellar developer docs (the monitoring
// and configuring pages describe the `quorum` command output and
// config-file quorum sets, not this checker's JSON). The format and
// bounds below were derived firsthand on 2026-12-17 by running a real
// stellar-core 30.0.0 binary against the P532 SCP quorum oracle
// (278/278 status agreements) and probing its error paths. This lint
// names, before core is invoked, the three behaviours that run found:
//
//   1. A node whose "qset" is missing or null is REJECTED by core
//      (exit 255, "'qset' must exist and be an object"). A system with
//      a missing quorum set therefore cannot be expressed in this
//      format at all — model it elsewhere, never as null.
//   2. A validator named in a qset but absent from the "nodes" list
//      is ACCEPTED by core. Stricter local models (P532's included)
//      refuse it. The two readings diverge at the door; the lint
//      warns instead of guessing which one a caller wants.
//   3. A threshold of 0, or above the number of entries at its level,
//      can never describe a working slice at that level.
//
// It also warns on a validator repeated inside one level: the 2026-12-17
// run did not probe core for that case, so the lint says so plainly
// instead of claiming either way.
//
// Input format (derived firsthand, see above):
//   {"nodes":[{"node":"<G...>","qset":{"t":<count>,
//      "v":["<G...>"|{"t":<count>,"v":[...]}]}}]}
// Usage: scp-core-json-lint <file.json>   |   --test

use std::collections::HashSet;

#[derive(Debug, Clone, PartialEq)]
enum V {
    Null,
    Num(i64),
    Str(String),
    Arr(Vec<V>),
    Obj(Vec<(String, V)>),
}

struct P<'a> {
    b: &'a [u8],
    i: usize,
}
impl<'a> P<'a> {
    fn ws(&mut self) {
        while self.i < self.b.len() && (self.b[self.i] as char).is_whitespace() {
            self.i += 1;
        }
    }
    fn val(&mut self) -> Result<V, String> {
        self.ws();
        match *self.b.get(self.i).ok_or("unexpected end")? as char {
            '{' => {
                self.i += 1;
                let mut o = Vec::new();
                loop {
                    self.ws();
                    if self.b.get(self.i) == Some(&b'}') {
                        self.i += 1;
                        return Ok(V::Obj(o));
                    }
                    let k = match self.val()? {
                        V::Str(s) => s,
                        _ => return Err("object key must be a string".into()),
                    };
                    self.ws();
                    if self.b.get(self.i) != Some(&b':') {
                        return Err("expected ':'".into());
                    }
                    self.i += 1;
                    let v = self.val()?;
                    o.push((k, v));
                    self.ws();
                    if self.b.get(self.i) == Some(&b',') {
                        self.i += 1;
                    }
                }
            }
            '[' => {
                self.i += 1;
                let mut a = Vec::new();
                loop {
                    self.ws();
                    if self.b.get(self.i) == Some(&b']') {
                        self.i += 1;
                        return Ok(V::Arr(a));
                    }
                    let v = self.val()?;
                    a.push(v);
                    self.ws();
                    if self.b.get(self.i) == Some(&b',') {
                        self.i += 1;
                    }
                }
            }
            '"' => {
                self.i += 1;
                let mut s = String::new();
                loop {
                    let c = *self.b.get(self.i).ok_or("unterminated string")?;
                    self.i += 1;
                    match c {
                        b'"' => return Ok(V::Str(s)),
                        b'\\' => {
                            let e = *self.b.get(self.i).ok_or("bad escape")?;
                            self.i += 1;
                            s.push(match e {
                                b'n' => '\n',
                                b't' => '\t',
                                b'r' => '\r',
                                _ => e as char,
                            });
                        }
                        _ => s.push(c as char),
                    }
                }
            }
            'n' if self.b[self.i..].starts_with(b"null") => {
                self.i += 4;
                Ok(V::Null)
            }
            't' if self.b[self.i..].starts_with(b"true") => {
                self.i += 4;
                Ok(V::Num(1))
            }
            'f' if self.b[self.i..].starts_with(b"false") => {
                self.i += 5;
                Ok(V::Num(0))
            }
            _ => {
                let start = self.i;
                while self.i < self.b.len()
                    && ((self.b[self.i] as char).is_ascii_digit() || self.b[self.i] == b'-')
                {
                    self.i += 1;
                }
                if start == self.i {
                    return Err(format!("unexpected byte at {}", self.i));
                }
                let t = std::str::from_utf8(&self.b[start..self.i]).unwrap();
                t.parse::<i64>()
                    .map(V::Num)
                    .map_err(|_| "bad number".to_string())
            }
        }
    }
}

fn get<'a>(o: &'a [(String, V)], k: &str) -> Option<&'a V> {
    o.iter().find(|(n, _)| n == k).map(|(_, v)| v)
}

fn lint_qset(
    q: &V,
    node_ids: &HashSet<String>,
    path: &str,
    out: &mut Vec<String>,
) {
    let o = match q {
        V::Obj(o) => o,
        _ => {
            out.push(format!(
                "FAIL {}: qset is not an object — core rejects this (exit 255)",
                path
            ));
            return;
        }
    };
    let t = match get(o, "t") {
        Some(V::Num(n)) => *n,
        _ => {
            out.push(format!("FAIL {}: missing numeric threshold 't'", path));
            return;
        }
    };
    let v = match get(o, "v") {
        Some(V::Arr(a)) => a,
        _ => {
            out.push(format!("FAIL {}: missing array 'v'", path));
            return;
        }
    };
    if t < 1 || t as usize > v.len() {
        out.push(format!(
            "FAIL {}: threshold {} cannot be met by {} entries at this level",
            path,
            t,
            v.len()
        ));
    }
    let mut seen: HashSet<&str> = HashSet::new();
    for (idx, e) in v.iter().enumerate() {
        match e {
            V::Str(s) => {
                if !seen.insert(s.as_str()) {
                    out.push(format!(
                        "WARN {}: validator {} repeated in one level — core's handling \
                         was not probed in the 2026-12-17 run; no claim either way",
                        path, s
                    ));
                }
                if !node_ids.contains(s) {
                    out.push(format!(
                        "WARN {}: validator {} has no entry in 'nodes' — core ACCEPTS \
                         this, stricter local models refuse it; the readings diverge",
                        path, s
                    ));
                }
            }
            V::Obj(_) => lint_qset(e, node_ids, &format!("{}.v[{}]", path, idx), out),
            _ => out.push(format!(
                "FAIL {}.v[{}]: entry is neither a validator string nor a nested qset",
                path, idx
            )),
        }
    }
}

fn lint(root: &V) -> Vec<String> {
    let mut out = Vec::new();
    let o = match root {
        V::Obj(o) => o,
        _ => return vec!["FAIL: top level is not an object".into()],
    };
    let nodes = match get(o, "nodes") {
        Some(V::Arr(a)) => a,
        _ => return vec!["FAIL: missing 'nodes' array".into()],
    };
    let mut ids: HashSet<String> = HashSet::new();
    for n in nodes {
        if let V::Obj(no) = n {
            if let Some(V::Str(s)) = get(no, "node") {
                ids.insert(s.clone());
            }
        }
    }
    if nodes.is_empty() {
        out.push("FAIL: 'nodes' is empty".into());
    }
    for (i, n) in nodes.iter().enumerate() {
        let path = format!("nodes[{}]", i);
        let no = match n {
            V::Obj(o) => o,
            _ => {
                out.push(format!("FAIL {}: node entry is not an object", path));
                continue;
            }
        };
        match get(no, "qset") {
            None | Some(V::Null) => out.push(format!(
                "FAIL {}: qset missing or null — core rejects this (exit 255, \
                 'qset' must exist and be an object); a node with no quorum set \
                 cannot be expressed in this format",
                path
            )),
            Some(q) => lint_qset(q, &ids, &path, &mut out),
        }
    }
    if out.is_empty() {
        out.push(format!(
            "OK: {} node(s), every qset shaped as core's checker accepts, \
             no divergence warnings",
            nodes.len()
        ));
    }
    out
}

fn parse(text: &str) -> Result<V, String> {
    let mut p = P { b: text.as_bytes(), i: 0 };
    let v = p.val()?;
    p.ws();
    if p.i != text.len() {
        return Err("trailing bytes after value".into());
    }
    Ok(v)
}

fn has(lines: &[String], frag: &str) -> bool {
    lines.iter().any(|l| l.contains(frag))
}

fn test() {
    let ok = parse(
        r#"{"nodes":[
          {"node":"GA","qset":{"t":2,"v":["GA","GB","GC"]}},
          {"node":"GB","qset":{"t":2,"v":["GA","GB","GC"]}},
          {"node":"GC","qset":{"t":1,"v":[{"t":2,"v":["GA","GB","GC"]}]}}]}"#,
    )
    .unwrap();
    assert!(has(&lint(&ok), "OK: 3 node(s)"), "{:?}", lint(&ok));

    let null_qset = parse(r#"{"nodes":[{"node":"GA","qset":null}]}"#).unwrap();
    assert!(has(&lint(&null_qset), "core rejects this"), "{:?}", lint(&null_qset));

    let missing_qset = parse(r#"{"nodes":[{"node":"GA"}]}"#).unwrap();
    assert!(has(&lint(&missing_qset), "cannot be expressed"));

    let unknown = parse(
        r#"{"nodes":[{"node":"GA","qset":{"t":1,"v":["GA","GZ"]}}]}"#,
    )
    .unwrap();
    assert!(has(&lint(&unknown), "core ACCEPTS"), "{:?}", lint(&unknown));

    let bad_t = parse(
        r#"{"nodes":[{"node":"GA","qset":{"t":3,"v":["GA","GB"]}},
                      {"node":"GB","qset":{"t":1,"v":["GA"]}}]}"#,
    )
    .unwrap();
    assert!(has(&lint(&bad_t), "cannot be met"), "{:?}", lint(&bad_t));

    let dup = parse(
        r#"{"nodes":[{"node":"GA","qset":{"t":1,"v":["GA","GA"]}}]}"#,
    )
    .unwrap();
    assert!(has(&lint(&dup), "not probed"), "{:?}", lint(&dup));

    assert!(parse("{not json").is_err());
    println!("scp-core-json-lint: all tests passed (ok, null qset, missing qset, unknown validator, bad threshold, duplicate, bad json)");
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if args.iter().any(|a| a == "--test") {
        test();
        return;
    }
    let path = match args.first() {
        Some(p) => p.clone(),
        None => {
            eprintln!("usage: scp-core-json-lint <file.json> | --test");
            std::process::exit(2);
        }
    };
    let text = match std::fs::read_to_string(&path) {
        Ok(t) => t,
        Err(e) => {
            eprintln!("error: cannot read {}: {}", path, e);
            std::process::exit(2);
        }
    };
    match parse(&text) {
        Ok(v) => {
            let lines = lint(&v);
            let fail = lines.iter().any(|l| l.starts_with("FAIL"));
            for l in &lines {
                println!("{}", l);
            }
            std::process::exit(if fail { 1 } else { 0 });
        }
        Err(e) => {
            println!("FAIL: not valid JSON for this checker: {}", e);
            std::process::exit(1);
        }
    }
}
