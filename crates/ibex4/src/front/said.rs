//! How the program writes something that turns out not to be a function, or not to be iterable, for the error's
//! message: `a.b is not a function`.

use oxc_ast::ast::*;

const LONGEST: usize = 80;
const VALUE: &str = "(intermediate value)";

pub(crate) fn said(e: &Expression) -> String {
    let s = write(e);
    if s.chars().count() <= LONGEST { s } else { VALUE.into() }
}

fn write(e: &Expression) -> String {
    let list = |l: &str, x: &Expression, op: &str, y: &Expression, r: &str| format!("{l}{} {op} {}{r}", write(x), write(y));
    let dot = |optional: bool| if optional { "?" } else { "" };
    match e.get_inner_expression() {
        Expression::Identifier(i) => i.name.to_string(),
        Expression::ThisExpression(_) => "this".into(),
        Expression::NullLiteral(_) => "null".into(),
        Expression::BooleanLiteral(b) => b.value.to_string(),
        Expression::NumericLiteral(n) => number(n.value),
        Expression::StringLiteral(s) => format!("\"{}\"", s.value.display()),
        Expression::StaticMemberExpression(m) => format!("{}{}.{}", write(&m.object), dot(m.optional), m.property.name),
        Expression::PrivateFieldExpression(m) => format!("{}{}.#{}", write(&m.object), dot(m.optional), m.field.name),
        Expression::ComputedMemberExpression(m) => match (m.expression.get_inner_expression(), plain(&m.expression)) {
            (Expression::StringLiteral(s), _) => format!("{}{}.{}", write(&m.object), dot(m.optional), s.value.display()),
            (_, Some(s)) => format!("{}{}.{s}", write(&m.object), dot(m.optional)),
            (k, _) => format!("{}{}[{}]", write(&m.object), if m.optional { "?." } else { "" }, write(k)),
        },
        Expression::ObjectExpression(o) => format!("{{{}}}", VALUE.repeat(o.properties.len())),
        Expression::ArrayExpression(a) => {
            let items = a.elements.iter().map(|e| match e {
                ArrayExpressionElement::SpreadElement(s) => format!("(...{})", write(&s.argument)),
                ArrayExpressionElement::Elision(_) => VALUE.into(),
                e => write(e.to_expression()),
            });
            format!("[{}]", items.collect::<Vec<_>>().join(","))
        }
        Expression::RegExpLiteral(r) => r.regex.to_string(),
        Expression::TemplateLiteral(t) => plain(e).map_or_else(|| t.expressions.iter().map(write).collect(), |s| format!("\"{s}\"")),
        Expression::UnaryExpression(u) => match u.argument.get_inner_expression() {
            Expression::NumericLiteral(n) if u.operator == UnaryOperator::UnaryNegation => format!("-{}", number(n.value)),
            x => format!("({}{}{})", u.operator.as_str(), if u.operator.is_keyword() { " " } else { "" }, write(x)),
        },
        Expression::ConditionalExpression(_) => VALUE.repeat(3),
        Expression::ChainExpression(c) => match &c.expression {
            ChainElement::CallExpression(c) => format!("{}(...)", write(&c.callee)),
            ChainElement::StaticMemberExpression(m) => format!("{}{}.{}", write(&m.object), dot(m.optional), m.property.name),
            ChainElement::PrivateFieldExpression(m) => format!("{}{}.#{}", write(&m.object), dot(m.optional), m.field.name),
            _ => VALUE.into(),
        },
        Expression::CallExpression(c) => format!("{}(...)", write(&c.callee)),
        Expression::BinaryExpression(b) => list("(", &b.left, b.operator.as_str(), &b.right, ")"),
        Expression::LogicalExpression(b) => list("(", &b.left, b.operator.as_str(), &b.right, ")"),
        Expression::SequenceExpression(s) => format!("({})", s.expressions.iter().map(write).collect::<Vec<_>>().join(" , ")),
        _ => VALUE.into(),
    }
}
/// The text of a template with nothing to fill in.
fn plain(e: &Expression) -> Option<String> {
    match e.get_inner_expression() {
        Expression::TemplateLiteral(t) if t.expressions.is_empty() => t.quasis[0].value.cooked.as_ref().map(|s| s.display().to_string()),
        _ => None,
    }
}
fn number(x: f64) -> String {
    if x.fract() == 0.0 && x.abs() < 1e21 { format!("{x:.0}") } else { x.to_string() }
}
/// The same for what a declaration takes apart. Values of properties, methods and operators only say what they are.
pub(crate) fn declared(e: &Expression) -> Option<String> {
    match e.get_inner_expression() {
        Expression::CallExpression(c) if !matches!(c.callee.get_inner_expression(), Expression::Identifier(_)) => None,
        Expression::NewExpression(n) => Some(format!("{} is not a function or its return value", said(&n.callee))),
        Expression::UnaryExpression(u) if !u.operator.is_keyword() => Some(said(e)),
        Expression::StaticMemberExpression(_) | Expression::ComputedMemberExpression(_) | Expression::PrivateFieldExpression(_) | Expression::ChainExpression(_) => None,
        Expression::BinaryExpression(_) | Expression::LogicalExpression(_) => None,
        _ => Some(iterated(e)),
    }
}
/// What an expression that should be iterable says: a call may also have the wrong function to blame.
pub(crate) fn iterated(e: &Expression) -> String {
    match e.get_inner_expression() {
        Expression::CallExpression(c) => format!("{} is not a function or its return value", said(&c.callee)),
        _ => said(e),
    }
}
