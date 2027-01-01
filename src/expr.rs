use std::collections::HashMap;

/// Runtime entity animation environment matching OptiFine / EMF CEM variable names.
#[derive(Clone, Debug, Default)]
pub struct AnimContext {
    pub vars: HashMap<String, f64>,
}

impl AnimContext {
    pub fn with_defaults(age: f64, limb_swing: f64, limb_speed: f64, head_yaw: f64, head_pitch: f64) -> Self {
        let mut vars = HashMap::new();
        vars.insert("pi".into(), std::f64::consts::PI);
        vars.insert("true".into(), 1.0);
        vars.insert("false".into(), 0.0);
        vars.insert("age".into(), age);
        vars.insert("time".into(), age);
        vars.insert("limb_swing".into(), limb_swing);
        vars.insert("limb_speed".into(), limb_speed);
        vars.insert("head_yaw".into(), head_yaw);
        vars.insert("head_pitch".into(), head_pitch);
        vars.insert("health".into(), 20.0);
        vars.insert("max_health".into(), 20.0);
        vars.insert("is_hurt".into(), 0.0);
        vars.insert("is_riding".into(), 0.0);
        vars.insert("is_child".into(), 0.0);
        vars.insert("is_in_water".into(), 0.0);
        vars.insert("is_on_ground".into(), 1.0);
        Self { vars }
    }

    pub fn set(&mut self, name: impl Into<String>, value: f64) {
        self.vars.insert(name.into(), value);
    }

    pub fn get(&self, name: &str) -> f64 {
        self.vars.get(name).copied().unwrap_or(0.0)
    }
}

/// Recursive-descent evaluator for OptiFine/EMF CEM animation expressions.
/// Supports `+ - * / % ^`, comparisons, boolean ops (`&&`, `||`, `!`),
/// ternary `c ? a : b`, parentheses, variables, and standard math functions.
pub fn eval_expr(input: &str, ctx: &AnimContext) -> f64 {
    let tokens = tokenize(input);
    let mut parser = Parser { tokens: &tokens, pos: 0, ctx };
    parser.parse_ternary()
}

#[derive(Clone, Debug, PartialEq)]
enum Tok {
    Num(f64),
    Ident(String),
    Op(String),
    LParen,
    RParen,
    Comma,
    QMark,
    Colon,
}

fn tokenize(s: &str) -> Vec<Tok> {
    let bytes: Vec<char> = s.chars().collect();
    let mut out = Vec::new();
    let mut i = 0;
    while i < bytes.len() {
        let c = bytes[i];
        if c.is_whitespace() {
            i += 1;
            continue;
        }
        if c.is_ascii_digit() || c == '.' {
            let start = i;
            while i < bytes.len() && (bytes[i].is_ascii_digit() || bytes[i] == '.') {
                i += 1;
            }
            let num: String = bytes[start..i].iter().collect();
            if let Ok(v) = num.parse::<f64>() {
                out.push(Tok::Num(v));
            }
            continue;
        }
        if c.is_ascii_alphabetic() || c == '_' {
            let start = i;
            while i < bytes.len() && (bytes[i].is_ascii_alphanumeric() || bytes[i] == '_' || bytes[i] == '.') {
                i += 1;
            }
            let id: String = bytes[start..i].iter().collect();
            out.push(Tok::Ident(id));
            continue;
        }
        match c {
            '(' => { out.push(Tok::LParen); i += 1; }
            ')' => { out.push(Tok::RParen); i += 1; }
            ',' => { out.push(Tok::Comma); i += 1; }
            '?' => { out.push(Tok::QMark); i += 1; }
            ':' => { out.push(Tok::Colon); i += 1; }
            _ => {
                let two = if i + 1 < bytes.len() {
                    let pair: String = [c, bytes[i + 1]].iter().collect();
                    matches!(pair.as_str(), "==" | "!=" | "<=" | ">=" | "&&" | "||").then_some(pair)
                } else {
                    None
                };
                if let Some(op) = two {
                    out.push(Tok::Op(op));
                    i += 2;
                } else {
                    out.push(Tok::Op(c.to_string()));
                    i += 1;
                }
            }
        }
    }
    out
}

struct Parser<'a> {
    tokens: &'a [Tok],
    pos: usize,
    ctx: &'a AnimContext,
}

impl Parser<'_> {
    fn peek(&self) -> Option<&Tok> {
        self.tokens.get(self.pos)
    }

    fn next(&mut self) -> Option<&Tok> {
        let tok = self.tokens.get(self.pos);
        if tok.is_some() {
            self.pos += 1;
        }
        tok
    }

    fn eat_op(&mut self, op: &str) -> bool {
        if matches!(self.peek(), Some(Tok::Op(o)) if o == op) {
            self.pos += 1;
            true
        } else {
            false
        }
    }

    fn parse_ternary(&mut self) -> f64 {
        let cond = self.parse_or();
        if matches!(self.peek(), Some(Tok::QMark)) {
            self.pos += 1;
            let a = self.parse_ternary();
            if matches!(self.peek(), Some(Tok::Colon)) {
                self.pos += 1;
            }
            let b = self.parse_ternary();
            if cond != 0.0 { a } else { b }
        } else {
            cond
        }
    }

    fn parse_or(&mut self) -> f64 {
        let mut lhs = self.parse_and();
        while self.eat_op("||") {
            let rhs = self.parse_and();
            lhs = if lhs != 0.0 || rhs != 0.0 { 1.0 } else { 0.0 };
        }
        lhs
    }

    fn parse_and(&mut self) -> f64 {
        let mut lhs = self.parse_cmp();
        while self.eat_op("&&") {
            let rhs = self.parse_cmp();
            lhs = if lhs != 0.0 && rhs != 0.0 { 1.0 } else { 0.0 };
        }
        lhs
    }

    fn parse_cmp(&mut self) -> f64 {
        let mut lhs = self.parse_add();
        loop {
            if self.eat_op("==") {
                let rhs = self.parse_add();
                lhs = if (lhs - rhs).abs() < 1e-6 { 1.0 } else { 0.0 };
            } else if self.eat_op("!=") {
                let rhs = self.parse_add();
                lhs = if (lhs - rhs).abs() >= 1e-6 { 1.0 } else { 0.0 };
            } else if self.eat_op("<=") {
                lhs = if lhs <= self.parse_add() { 1.0 } else { 0.0 };
            } else if self.eat_op(">=") {
                lhs = if lhs >= self.parse_add() { 1.0 } else { 0.0 };
            } else if self.eat_op("<") {
                lhs = if lhs < self.parse_add() { 1.0 } else { 0.0 };
            } else if self.eat_op(">") {
                lhs = if lhs > self.parse_add() { 1.0 } else { 0.0 };
            } else {
                break;
            }
        }
        lhs
    }

    fn parse_add(&mut self) -> f64 {
        let mut lhs = self.parse_mul();
        loop {
            if self.eat_op("+") {
                lhs += self.parse_mul();
            } else if self.eat_op("-") {
                lhs -= self.parse_mul();
            } else {
                break;
            }
        }
        lhs
    }

    fn parse_mul(&mut self) -> f64 {
        let mut lhs = self.parse_pow();
        loop {
            if self.eat_op("*") {
                lhs *= self.parse_pow();
            } else if self.eat_op("/") {
                let rhs = self.parse_pow();
                lhs = if rhs.abs() < 1e-9 { 0.0 } else { lhs / rhs };
            } else if self.eat_op("%") {
                let rhs = self.parse_pow();
                lhs = if rhs.abs() < 1e-9 { 0.0 } else { lhs % rhs };
            } else {
                break;
            }
        }
        lhs
    }

    fn parse_pow(&mut self) -> f64 {
        let lhs = self.parse_unary();
        if self.eat_op("^") {
            lhs.powf(self.parse_pow())
        } else {
            lhs
        }
    }

    fn parse_unary(&mut self) -> f64 {
        if self.eat_op("-") {
            return -self.parse_unary();
        }
        if self.eat_op("+") {
            return self.parse_unary();
        }
        if self.eat_op("!") {
            return if self.parse_unary() == 0.0 { 1.0 } else { 0.0 };
        }
        self.parse_primary()
    }

    fn parse_primary(&mut self) -> f64 {
        match self.next().cloned() {
            Some(Tok::Num(v)) => v,
            Some(Tok::LParen) => {
                let v = self.parse_ternary();
                if matches!(self.peek(), Some(Tok::RParen)) {
                    self.pos += 1;
                }
                v
            }
            Some(Tok::Ident(name)) => {
                if matches!(self.peek(), Some(Tok::LParen)) {
                    self.pos += 1;
                    let mut args = Vec::new();
                    if !matches!(self.peek(), Some(Tok::RParen)) {
                        loop {
                            args.push(self.parse_ternary());
                            if matches!(self.peek(), Some(Tok::Comma)) {
                                self.pos += 1;
                            } else {
                                break;
                            }
                        }
                    }
                    if matches!(self.peek(), Some(Tok::RParen)) {
                        self.pos += 1;
                    }
                    call_fn(&name, &args)
                } else {
                    self.ctx.get(&name)
                }
            }
            _ => 0.0,
        }
    }
}

fn call_fn(name: &str, args: &[f64]) -> f64 {
    let a = |i: usize| args.get(i).copied().unwrap_or(0.0);
    match name {
        "sin" => a(0).sin(),
        "cos" => a(0).cos(),
        "tan" => a(0).tan(),
        "asin" => a(0).clamp(-1.0, 1.0).asin(),
        "acos" => a(0).clamp(-1.0, 1.0).acos(),
        "atan" => a(0).atan(),
        "atan2" => a(0).atan2(a(1)),
        "abs" => a(0).abs(),
        "sqrt" => a(0).max(0.0).sqrt(),
        "floor" => a(0).floor(),
        "ceil" => a(0).ceil(),
        "round" => a(0).round(),
        "frac" => a(0).fract(),
        "torad" => a(0).to_radians(),
        "todeg" => a(0).to_degrees(),
        "min" => args.iter().copied().fold(f64::INFINITY, f64::min),
        "max" => args.iter().copied().fold(f64::NEG_INFINITY, f64::max),
        "clamp" => a(0).clamp(a(1), a(2)),
        "lerp" => a(1) + (a(2) - a(1)) * a(0),
        "pow" => a(0).powf(a(1)),
        "if" => if a(0) != 0.0 { a(1) } else { a(2) },
        "between" => if a(0) >= a(1) && a(0) <= a(2) { 1.0 } else { 0.0 },
        "fmod" => {
            let d = a(1);
            if d.abs() < 1e-9 { 0.0 } else { a(0).rem_euclid(d) }
        }
        "smooth" => {
            let x = a(0).clamp(0.0, 1.0);
            x * x * (3.0 - 2.0 * x)
        }
        _ => 0.0,
    }
}
