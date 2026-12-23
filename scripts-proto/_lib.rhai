// Shared rules for script generators: `import "_lib" as lib;`.

// Refuses fields the generator does not know, naming the ones it does.
fn only(s, allowed) {
    let bad = [];
    for k in s.keys() { if !allowed.contains(k) { bad.push(k); } }
    if bad.len() > 0 { throw `unknown field(s) ${bad}; the fields are ${allowed}`; }
}
fn need(s, k) {
    if !s.contains(k) { throw `${k} is needed`; }
    s[k]
}
fn or(s, k, d) { if s.contains(k) { s[k] } else { d } }
fn lo(a, b) { if a < b { a } else { b } }
fn hi(a, b) { if a > b { a } else { b } }
fn clamp(x, a, b) { lo(hi(x, a), b) }
fn rad(d) { d * PI() / 180.0 }
// A number in [a, b] or a refusal that says so.
fn within(name, x, a, b) {
    if type_of(x) != "f64" && type_of(x) != "i64" { throw `${name} must be a number`; }
    if x < a || x > b { throw `${name} ${x} must be between ${round1(a)} and ${round1(b)}`; }
    x
}
fn round1(x) { (x * 10.0).round() / 10.0 }
fn one_of(name, x, options) {
    if !options.contains(x) { throw `${name} must be one of ${options}, not ${x}`; }
    x
}
