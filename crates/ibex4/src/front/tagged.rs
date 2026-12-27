//! Tagged templates: calls that get the texts of a template as a list, and then the values between them.
//!
//! @ref LLP 0038#7-the-compiler — one frozen list for each place, made when control first gets there
use super::said::said;
use super::*;
use crate::ty::UNDEF;

impl<'a> Front<'a> {
    pub(super) fn tagged(&mut self, t: &'a TaggedTemplateExpression<'a>) -> V {
        let pos = t.span.start;
        if self.is_raw(&t.tag) {
            return self.raw_text(&t.quasi, pos);
        }
        let (f, this) = self.callee(&t.tag, t.span);
        let mut a = vec![f, this, self.texts(&t.quasi, pos)];
        for e in &t.quasi.expressions {
            a.push(self.expr(e));
        }
        let v = self.emit(Op::Call, &a, pos);
        self.forget(None);
        self.tell(v, said(&t.tag))
    }
    /// `String.raw`, which needs no list if it's used right here.
    fn is_raw(&self, tag: &'a Expression<'a>) -> bool {
        let Expression::StaticMemberExpression(m) = tag.get_inner_expression() else { return false };
        let string = matches!(m.object.get_inner_expression(), Expression::Identifier(i) if i.name == "String" && self.symbol(i).is_none());
        string && m.property.name == "raw"
    }
    /// All values are there before the first one becomes a text.
    fn raw_text(&mut self, t: &'a TemplateLiteral<'a>, pos: u32) -> V {
        let values: Vec<V> = t.expressions.iter().map(|e| self.expr(e)).collect();
        let first = self.p.atoms.str(&t.quasis[0].value.raw);
        let mut out = self.emit(Op::Str(first), &[], pos);
        for (v, q) in values.into_iter().zip(&t.quasis[1..]) {
            let v = self.emit(Op::Un(UnOp::ToStr), &[v], pos);
            out = self.emit(Op::Bin(BinOp::Add), &[out, v], pos);
            let q = self.p.atoms.str(&q.value.raw);
            let q = self.emit(Op::Str(q), &[], pos);
            out = self.emit(Op::Bin(BinOp::Add), &[out, q], pos);
        }
        out
    }
    /// The texts of a template: the same list every time. Where an escape means nothing, it holds `undefined`.
    fn texts(&mut self, t: &'a TemplateLiteral<'a>, pos: u32) -> V {
        self.p.globals.push(GlobalInfo { name: "the texts of a template".into(), constant: false, declared: false, hoisted: false, scope: u32::MAX });
        let g = self.p.globals.len() as u32 - 1;
        let (make, have, end, out) = (self.block(), self.block(), self.block(), self.temp());
        let (list, none) = (self.emit(Op::GetGlobal(g), &[], pos), self.undef());
        let is = self.emit(Op::Bin(BinOp::SEq), &[list, none], pos);
        self.branch(is, make, have, vec![], vec![(list, Rk::Not(UNDEF), None)], pos);
        self.start(have);
        self.write(out, list);
        self.jump(end);
        self.start(make);
        let [cooked, raw] = [true, false].map(|cooked| {
            let texts: Vec<V> = t.quasis.iter().map(|q| match q.value.cooked {
                Some(c) if cooked => self.text(c.as_bytes(), pos),
                None if cooked => self.undef(),
                _ => self.text(q.value.raw.as_bytes(), pos),
            }).collect();
            self.emit(Op::NewArr, &texts, pos)
        });
        let raw = self.ask("Object.freeze", &[raw], pos);
        let value = self.p.atoms.str("value");
        let how = self.emit(Op::NewObj([value].into()), &[raw], pos);
        let name = self.text(b"raw", pos);
        let list = self.ask("Object.defineProperty", &[cooked, name, how], pos);
        let list = self.ask("Object.freeze", &[list], pos);
        self.emit(Op::SetGlobal(g), &[list], pos);
        self.write(out, list);
        self.jump(end);
        self.start(end);
        self.read(out)
    }
    fn text(&mut self, bytes: &[u8], pos: u32) -> V {
        let a = self.p.atoms.add(bytes);
        self.emit(Op::Str(a), &[], pos)
    }
}
