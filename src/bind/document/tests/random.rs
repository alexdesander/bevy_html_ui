//! Random documents under random changes of their data. After each change,
//! a document has to equal a fresh build, and one whose bindings are expanded
//! by hand.

use super::*;

/// The expressions random documents use.
const EXPRESSIONS: [&str; 18] = [
    "p.hp",
    "p.hp * 2",
    "p.name",
    "p.alive",
    "!p.alive",
    "p.items[0]",
    "p.items | len",
    "p.target.name",
    "p.nope",
    "p.items",
    "q.n",
    "q.n > 2 ? 'big' : ''",
    "p.speed",
    "p.hp > 3",
    "''",
    "null",
    "p.color",
    "p.state == 'Dead'",
];

const CLASSES: [&str; 4] = ["c1", "on", "dead", "big"];

/// An element of a random document: its tag, attributes as written and
/// children; a child is an element or a text template.
struct Element {
    tag: &'static str,
    attributes: Vec<(String, String)>,
    children: Vec<Result<Element, String>>,
}

/// The loops random documents use: the attribute's value, the names it
/// brings into scope and the expressions that read them. The ones over
/// `bag.items` go only inside a loop over the bags; the one named `p` hides
/// the source.
const LOOPS: [(&str, &[&str], &[&str]); 4] = [
    (
        "it, i : p.items",
        &["it", "i"],
        &["it", "i", "i % 2 == 0", "it + '!'"],
    ),
    (
        "bag : p.bags",
        &["bag"],
        &["bag.name", "bag.open", "bag.items | len", "bag.items[0]"],
    ),
    (
        "it, i : bag.items",
        &["it", "i"],
        &["it", "i", "i > 0", "it + i"],
    ),
    ("p : p.items", &["p"], &["p", "p + '?'"]),
];

/// An expression; inside loops, often one that reads their names.
fn random_expression(random: &mut Random, scope: &[usize]) -> &'static str {
    if !scope.is_empty() && random.below(2) == 0 {
        let expressions = LOOPS[scope[random.below(scope.len())]].2;
        return random.pick(expressions);
    }
    EXPRESSIONS[random.below(EXPRESSIONS.len())]
}

fn random_template(random: &mut Random, plain: &[&str], scope: &[usize]) -> String {
    let mut text = String::new();
    for _ in 0..1 + random.below(3) {
        if random.below(2) == 0 {
            text.push_str(random.pick(plain));
        } else {
            let _ = write!(text, "{{{{{}}}}}", random_expression(random, scope));
        }
    }
    text
}

/// A random element under the loops `scope` (indices into [`LOOPS`]);
/// inside a `p` or a phrasing element, a phrasing one.
fn random_element(random: &mut Random, depth: usize, phrasing: bool, scope: &[usize]) -> Element {
    let tag = if phrasing {
        ["span", "b"][random.below(2)]
    } else {
        ["div", "p", "span", "b"][random.below(4)]
    };
    let mut attributes = Vec::new();
    let mut scope = scope.to_vec();
    if random.below(3) == 0 {
        let inside_bag = scope.contains(&1);
        let mut kind = random.below(if inside_bag { 4 } else { 3 });
        if kind == 2 && !inside_bag {
            kind = 3;
        }
        let kind = if kind == 3 && random.below(3) != 0 {
            0
        } else {
            kind
        };
        attributes.push(("data-for".to_owned(), LOOPS[kind].0.to_owned()));
        scope.push(kind);
    }
    if random.below(4) == 0 {
        let condition = random_expression(random, &scope).to_owned();
        attributes.push(("data-if".to_owned(), condition));
    }
    let scope = &scope[..];
    let mut add = |name: String, value: String| {
        if !attributes.iter().any(|(own, _)| *own == name) {
            attributes.push((name, value));
        }
    };
    for _ in 0..random.below(5) {
        match random.below(10) {
            0 => add(
                "class".into(),
                random_template(random, &["c1 ", " on", "x "], scope),
            ),
            1 => add("class".into(), random.pick(&CLASSES).into()),
            2 => add("style".into(), "color: rgb(0, 0, 255)".into()),
            3 => add(
                "style".into(),
                format!("width: {{{{{}}}}}px", random_expression(random, scope)),
            ),
            4 => add(
                format!("data-class-{}", random.pick(&CLASSES)),
                random_expression(random, scope).into(),
            ),
            5 => {
                let property = random.pick(&["width", "color", "padding-left"]);
                let value = random.pick(&[
                    "p.hp + 'px'",
                    "p.color",
                    "p.alive ? 'green' : null",
                    "p.items",
                    "q.n + 'px'",
                ]);
                add(format!("data-style-{property}"), value.into());
            }
            6 => add(
                format!(
                    "data-attr-{}",
                    random.pick(&["title", "class", "style", "id"])
                ),
                random_expression(random, scope).into(),
            ),
            7 => add(
                "title".into(),
                random_template(random, &["t ", "&amp;"], scope),
            ),
            8 => add("data-show".into(), random_expression(random, scope).into()),
            _ => add("data-x".into(), random_template(random, &["1", ""], scope)),
        }
    }
    let mut children = Vec::new();
    for _ in 0..random.below(4) {
        if depth > 0 && random.below(2) == 0 {
            children.push(Ok(random_element(random, depth - 1, tag != "div", scope)));
        } else {
            children.push(Err(random_template(
                random,
                &["a ", " b", "&lt;", " "],
                scope,
            )));
        }
    }
    Element {
        tag,
        attributes,
        children,
    }
}

fn write_element(element: &Element, out: &mut String) {
    let _ = write!(out, "<{}", element.tag);
    for (name, value) in &element.attributes {
        let _ = write!(out, " {name}=\"{value}\"");
    }
    out.push('>');
    for child in &element.children {
        match child {
            Ok(element) => write_element(element, out),
            Err(text) => {
                // Comments keep text templates apart, as in the source.
                out.push_str(text);
                out.push_str("<!---->");
            }
        }
    }
    let _ = write!(out, "</{}>", element.tag);
}

/// Decodes the two references random documents use.
fn decode(text: &str) -> String {
    text.replace("&lt;", "<").replace("&amp;", "&")
}

fn escape(text: &str) -> String {
    text.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('"', "&quot;")
}

/// The sources under loop names, the innermost last.
struct Names<'s> {
    sources: &'s TestSources,
    names: Vec<(String, Value<'s>)>,
}

impl<'s> Scope<'s> for Names<'s> {
    fn get(&self, name: &str) -> Option<Value<'s>> {
        match self.names.iter().rev().find(|(own, _)| own == name) {
            Some((_, value)) => Some(value.clone()),
            None => self.sources.get(name),
        }
    }
}

/// The text of a template, `None` if it fails.
fn render<'s>(template: &str, sources: &dyn Scope<'s>) -> Option<String> {
    let Some(template) = Template::parse(template).unwrap() else {
        return Some(template.to_owned());
    };
    let mut text = String::new();
    template
        .render(sources, &Formatters::new(), &mut text, None)
        .ok()?;
    Some(text)
}

fn evaluate<'s>(expression: &str, sources: &dyn Scope<'s>) -> Option<Value<'s>> {
    Expression::parse(expression)
        .unwrap()
        .evaluate(sources, &Formatters::new(), None)
        .ok()
}

/// `data-attr-*`'s rule: false and null remove, true is empty, else the
/// text.
fn attribute_value<'s>(expression: &str, sources: &dyn Scope<'s>) -> Option<String> {
    match evaluate(expression, sources)? {
        Value::Null | Value::Bool(false) => None,
        Value::Bool(true) => Some(String::new()),
        value => {
            let mut text = String::new();
            value.to_text(&mut text).ok()?;
            Some(text)
        }
    }
}

fn truthy<'s>(expression: &str, sources: &dyn Scope<'s>) -> bool {
    evaluate(expression, sources).is_some_and(|value| value.truthy())
}

/// The element as static HTML, its loop and condition expanded by hand:
/// one copy per list entry, each under the loop's names, and only where
/// `data-if` is truthy.
fn expand<'s>(element: &Element, scope: &mut Names<'s>, out: &mut String) {
    let find = |name: &str| {
        element
            .attributes
            .iter()
            .find(|(own, _)| own == name)
            .map(|(_, value)| value.clone())
    };
    let condition = find("data-if");
    let Some(head) = find("data-for") else {
        if condition.is_none_or(|condition| truthy(&condition, scope)) {
            expand_copy(element, scope, out);
        }
        return;
    };
    let (names, list) = head.split_once(':').unwrap();
    let mut names = names.split(',').map(|name| name.trim().to_owned());
    let (item, index) = (names.next().unwrap(), names.next());
    let entries: Vec<Value<'s>> = match evaluate(list, scope) {
        Some(value) => value.list().map(Iterator::collect).unwrap_or_default(),
        None => Vec::new(),
    };
    for (position, entry) in entries.into_iter().enumerate() {
        let depth = scope.names.len();
        scope.names.push((item.clone(), entry));
        if let Some(index) = &index {
            let position = Value::Number(Number::from_u128(position as u128));
            scope.names.push((index.clone(), position));
        }
        if condition
            .as_ref()
            .is_none_or(|condition| truthy(condition, scope))
        {
            expand_copy(element, scope, out);
        }
        scope.names.truncate(depth);
    }
}

/// One copy of the element as static HTML, its bindings expanded by hand.
fn expand_copy<'s>(element: &Element, scope: &mut Names<'s>, out: &mut String) {
    let sources = &*scope;
    let find = |name: &str| {
        element
            .attributes
            .iter()
            .find(|(own, _)| own == name)
            .map(|(_, value)| decode(value))
    };
    let base = |name: &str| match find(&format!("data-attr-{name}")) {
        Some(expression) => attribute_value(&expression, sources),
        None => match find(name) {
            Some(value) if value.contains("{{") => render(&value, sources),
            value => value,
        },
    };
    let mut attributes: Vec<(String, String)> = Vec::new();
    for (name, value) in &element.attributes {
        let value = decode(value);
        let replaced = find(&format!("data-attr-{name}")).is_some();
        if name == "class" || name == "style" || replaced {
            // Composed below, or set by its `data-attr-*`.
        } else if is_binding_attribute(name) {
            attributes.push((name.clone(), value.clone()));
            if let Some(target) = name.strip_prefix("data-attr-")
                && target != "class"
                && target != "style"
                && let Some(text) = attribute_value(&value, sources)
            {
                attributes.push((target.into(), text));
            }
        } else if value.contains("{{") {
            attributes.extend(render(&value, sources).map(|text| (name.clone(), text)));
        } else {
            attributes.push((name.clone(), value));
        }
    }
    let toggles: Vec<(&str, bool)> = element
        .attributes
        .iter()
        .filter_map(|(name, value)| {
            Some((name.strip_prefix("data-class-")?, truthy(value, sources)))
        })
        .collect();
    let class = base("class");
    let class = if toggles.is_empty() {
        class
    } else {
        let mut words: Vec<&str> = class.as_deref().unwrap_or("").split_whitespace().collect();
        for (name, on) in &toggles {
            words.retain(|word| word != name);
            if *on {
                words.push(name);
            }
        }
        (class.is_some() || toggles.iter().any(|(_, on)| *on)).then(|| words.join(" "))
    };
    attributes.extend(class.map(|class| ("class".to_owned(), class)));
    let mut declarations: Vec<String> = element
        .attributes
        .iter()
        .filter_map(|(name, value)| {
            let property = name.strip_prefix("data-style-")?;
            let value = match evaluate(value, sources)? {
                Value::Null | Value::Bool(false) => return None,
                value => {
                    let mut text = String::new();
                    value.to_text(&mut text).ok()?;
                    text
                }
            };
            Some(format!("{property}: {value}"))
        })
        .collect();
    if find("data-show").is_some_and(|expression| !truthy(&expression, sources)) {
        declarations.push("display: none".into());
    }
    let style = base("style");
    let style = if declarations.is_empty() {
        style
    } else {
        let mut parts: Vec<String> = style
            .iter()
            .flat_map(|style| style.split(';'))
            .map(|part| part.trim().to_owned())
            .filter(|part| !part.is_empty())
            .collect();
        parts.extend(declarations);
        Some(parts.join("; "))
    };
    attributes.extend(style.map(|style| ("style".to_owned(), style)));
    let _ = write!(out, "<{}", element.tag);
    for (name, value) in attributes {
        let _ = write!(out, " {name}=\"{}\"", escape(&value));
    }
    out.push('>');
    for child in &element.children {
        match child {
            Ok(element) => expand(element, scope, out),
            Err(text) => {
                out.push_str(&escape(&render(&decode(text), &*scope).unwrap_or_default()));
                out.push_str("<!---->");
            }
        }
    }
    let _ = write!(out, "</{}>", element.tag);
}

/// The tree as a parse gives it: adjacent texts as one, empty texts left
/// out, attributes sorted by name.
fn normalized(dom: &Dom) -> String {
    fn walk(dom: &Dom, node: NodeId, out: &mut String) {
        let mut text = String::new();
        let flush = |text: &mut String, out: &mut String| {
            if !text.is_empty() {
                let _ = writeln!(out, "{text:?}");
                text.clear();
            }
        };
        for child in dom.children(node) {
            match dom.kind(child) {
                Some(NodeKind::Text(own)) => text.push_str(own),
                _ => {
                    flush(&mut text, out);
                    let mut attributes: Vec<(&str, &str)> = dom.attributes(child).collect();
                    attributes.sort();
                    let _ = writeln!(out, "<{}> {attributes:?}", dom.tag(child).unwrap_or("?"));
                    walk(dom, child, out);
                    out.push_str("</>\n");
                }
            }
        }
        flush(&mut text, out);
    }
    let mut out = String::new();
    walk(dom, dom.root(), &mut out);
    out
}

const CSS: &str = "body { margin: 0; font: 10px/1 Ahem } .c1 { color: rgb(255, 0, 0) } \
    .on { padding: 2px } .dead { display: none } .big { font-size: 20px } \
    div:empty { height: 3px; background: blue } [title] { border-left: 1px solid } \
    p + span { margin-left: 3px } span { display: inline-block } :empty + b { color: green }";

const VIEWPORT: Viewport = Viewport {
    width: 200.0,
    height: 200.0,
    scale: 1.0,
};

/// The document of `source`, laid out and painted.
fn laid_out(source: &str, sources: Option<&TestSources>, fonts: &mut TestFonts) -> Document {
    let mut document = bound_source(source);
    if let Some(sources) = sources {
        apply(&mut document, sources);
    }
    document.set_sheets(vec![sheet(CSS)]);
    document.set_viewport(VIEWPORT);
    document.update(&mut fonts.env());
    document
}

/// Compares the styles of the elements in tree order and the display lists.
fn same_rendering(a: &Document, b: &Document) -> Result<(), String> {
    let elements = |document: &Document| -> Vec<NodeId> {
        let dom = document.dom();
        dom.descendants(dom.root())
            .filter(|&node| dom.tag(node).is_some())
            .collect()
    };
    let (left, right) = (elements(a), elements(b));
    if left.len() != right.len() {
        return Err("the element counts differ".into());
    }
    for (x, y) in left.into_iter().zip(right) {
        if a.style(x) != b.style(y) {
            return Err(format!("the styles of {:?} differ", a.dom().tag(x)));
        }
    }
    let (x, y) = (dump::display_list(a), dump::display_list(b));
    if x != y {
        return Err(format!("the display lists differ:\n{x}\n---\n{y}"));
    }
    Ok(())
}

fn random_bag(random: &mut Random) -> Bag {
    Bag {
        name: random.pick(&["A", "B", "", "C d"]).into(),
        open: random.below(2) == 0,
        items: (0..random.below(4)).map(|i| format!("b{i}")).collect(),
    }
}

fn change(random: &mut Random, sources: &mut TestSources) -> String {
    match random.below(15) {
        9 | 10 => {
            let bag = random_bag(random);
            sources.change::<Player>("p", |p| p.bags.push(bag));
            "bag added".into()
        }
        11 => {
            let all = random.below(4) == 0;
            sources.change::<Player>("p", |p| {
                if all {
                    p.bags.clear();
                } else {
                    p.bags.pop();
                }
            });
            format!("bags shrunk, all {all}")
        }
        12 => {
            let rotate = random.below(2) == 0;
            sources.change::<Player>("p", |p| {
                if rotate && !p.bags.is_empty() {
                    p.bags.rotate_left(1);
                } else {
                    p.bags.reverse();
                }
            });
            format!("bags reordered, rotated {rotate}")
        }
        13 => {
            let (pick, field, bag) = (random.below(4), random.below(4), random_bag(random));
            sources.change::<Player>("p", |p| {
                let count = p.bags.len();
                let Some(entry) = p.bags.get_mut(pick % count.max(1)) else {
                    return;
                };
                match field {
                    0 => entry.name = bag.name,
                    1 => entry.open = !entry.open,
                    2 => entry.items = bag.items,
                    _ => entry.items.reverse(),
                }
            });
            format!("bag {pick} field {field} changed")
        }
        14 => {
            let grow = random.below(2) == 0;
            sources.change::<Player>("p", |p| {
                if grow {
                    p.items.push(format!("n{}", p.items.len()));
                } else {
                    p.items.reverse();
                }
            });
            format!("items grown {grow}")
        }
        0 => {
            let hp = random.below(12) as i32 - 2;
            sources.change::<Player>("p", |p| p.hp = hp);
            format!("hp {hp}")
        }
        1 => {
            let name = random.pick(&["Ann", "", "Bo b", "a<&b"]);
            sources.change::<Player>("p", |p| p.name = name.into());
            format!("name {name:?}")
        }
        2 => {
            sources.change::<Player>("p", |p| p.alive = !p.alive);
            "alive toggled".into()
        }
        3 => {
            let item = random.below(3);
            sources.change::<Player>("p", |p| {
                p.items = (0..item).map(|i| format!("i{i}")).collect();
            });
            format!("{item} items")
        }
        4 => {
            let target = random.below(2) == 0;
            sources.change::<Player>("p", |p| {
                p.target = target.then(|| Item {
                    name: "Wolf".into(),
                });
            });
            format!("target {target}")
        }
        5 => {
            let color = random.pick(&["red", "rgb(0, 9, 0)", "nonsense", ""]);
            sources.change::<Player>("p", |p| p.color = color.into());
            format!("color {color}")
        }
        6 => {
            if sources.map.remove("q").is_some() {
                "q removed".into()
            } else {
                let n = random.below(5) as u8;
                sources.set("q", Quest { n });
                format!("q {n}")
            }
        }
        7 => {
            sources.change::<Player>("p", |p| p.speed += 0.0);
            "p touched".into()
        }
        _ => {
            sources.change::<Player>("p", |p| {
                p.state = if p.state == State::Alive {
                    State::Dead
                } else {
                    State::Alive
                };
            });
            "state toggled".into()
        }
    }
}

fn differential(seed: u64, steps: usize) -> Result<(), String> {
    let mut random = Random::new(seed);
    let mut fonts = TestFonts::ahem();
    let elements: Vec<Element> = (0..1 + random.below(4))
        .map(|_| random_element(&mut random, 2, false, &[]))
        .collect();
    let mut body = String::new();
    for element in &elements {
        write_element(element, &mut body);
    }
    let source = source(&body);
    let mut sources = TestSources::with("p", player());
    if random.below(2) == 0 {
        sources.set("q", Quest { n: 3 });
    }
    let mut document = laid_out(&source, Some(&sources), &mut fonts);
    let mut log = Vec::new();
    for _ in 0..steps {
        for _ in 0..1 + random.below(3) {
            log.push(change(&mut random, &mut sources));
        }
        apply(&mut document, &sources);
        document.update(&mut fonts.env());
        let fail = |error: String| format!("seed {seed}: {body}\nafter {log:?}\n{error}");
        let fresh = laid_out(&source, Some(&sources), &mut fonts);
        let (found, expected) = (dump::tree(document.dom()), dump::tree(fresh.dom()));
        if found != expected {
            return Err(fail(format!("the trees differ:\n{found}\n---\n{expected}")));
        }
        same_rendering(&document, &fresh).map_err(fail)?;
        let mut expanded = String::new();
        for element in &elements {
            let mut scope = Names {
                sources: &sources,
                names: Vec::new(),
            };
            expand(element, &mut scope, &mut expanded);
        }
        let expanded = laid_out(&self::source(&expanded), None, &mut fonts);
        let (found, expected) = (normalized(document.dom()), normalized(expanded.dom()));
        if found != expected {
            return Err(fail(format!(
                "the tree differs from the expanded one:\n{found}\n---\n{expected}"
            )));
        }
        same_rendering(&document, &expanded).map_err(fail)?;
    }
    Ok(())
}

#[test]
fn bound_documents_after_random_data_changes_equal_fresh_builds_and_hand_expanded_ones() {
    for seed in 0..300 {
        if let Err(error) = differential(seed, 6) {
            panic!("{error}");
        }
    }
}
