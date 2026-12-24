//! How the program writes something that turns out not to be a function, or not to be iterable, for the error's
//! message: `a.b is not a function`.

use oxc_ast::ast::*;

const LONGEST: usize = 80;

pub(crate) fn said(e: &Expression) -> String {
    let s = write(e);
    if s.chars().count() <= LONGEST { s } else { "(intermediate value)".into() }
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
        Expression::ComputedMemberExpression(m) => match m.expression.get_inner_expression() {
            Expression::StringLiteral(s) => format!("{}{}.{}", write(&m.object), dot(m.optional), s.value.display()),
            k => format!("{}{}[{}]", write(&m.object), if m.optional { "?." } else { "" }, write(k)),
        },
        Expression::ChainExpression(c) => match &c.expression {
            ChainElement::CallExpression(c) => format!("{}(...)", write(&c.callee)),
            ChainElement::StaticMemberExpression(m) => format!("{}{}.{}", write(&m.object), dot(m.optional), m.property.name),
            ChainElement::PrivateFieldExpression(m) => format!("{}{}.#{}", write(&m.object), dot(m.optional), m.field.name),
            _ => "(intermediate value)".into(),
        },
        Expression::CallExpression(c) => format!("{}(...)", write(&c.callee)),
        Expression::BinaryExpression(b) => list("(", &b.left, b.operator.as_str(), &b.right, ")"),
        Expression::LogicalExpression(b) => list("(", &b.left, b.operator.as_str(), &b.right, ")"),
        Expression::SequenceExpression(s) => format!("({})", s.expressions.iter().map(write).collect::<Vec<_>>().join(" , ")),
        _ => "(intermediate value)".into(),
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
        Expression::UnaryExpression(u) if !u.operator.is_keyword() => Some(format!("({}{})", u.operator.as_str(), said(&u.argument))),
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
